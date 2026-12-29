//! Learns the evaluation weights from the results of human games by logistic
//! regression. Input: one game per line, "1-0 e4 e5 Nf3 ...".
//!   tune games.txt engine/src/weights.rs [passes]
use shazhao_engine::{eval::*, movegen::*, pgn::parse_san, play::Random, position::*};
use std::{fmt::Write, thread};

const PER_GAME: usize = 7;
/// Rating points to winning chances, the usual logistic scale.
const SCALE: f32 = std::f32::consts::LN_10 / 400.0;

struct Counts([i16; COUNT]);
impl Sink for Counts { fn add(&mut self, index: usize, colour: usize, count: i32) { self.0[index] += if colour == WHITE { count as i16 } else { -count as i16 }; } }

struct Sample { terms: Box<[(u16, i8)]>, phase: f32, result: f32 }

fn quiet(p: &Position) -> bool {
    if p.in_check() { return false; }
    let mut list = MoveList::new();
    generate(p, true, &mut list);
    !list.as_slice().iter().any(|&m| p.see(m) > 0)
}

fn samples(lines: &[&str], seed: u64) -> Vec<Sample> {
    let (mut out, mut random) = (Vec::new(), Random(seed));
    for line in lines {
        let mut words = line.split(' ');
        let result = match words.next() { Some("1-0") => 1.0, Some("0-1") => 0.0, _ => 0.5 };
        let (mut p, mut seen) = (Position::start(), Vec::new());
        for (ply, word) in words.enumerate() {
            let Some(m) = parse_san(&p, word) else { break };
            p = p.play(m).unwrap();
            if ply >= 10 && quiet(&p) { seen.push(p.clone()); }
        }
        for _ in 0..PER_GAME.min(seen.len() / 3) {
            let p = seen.swap_remove((random.next() * seen.len() as f64) as usize);
            let mut counts = Counts([0; COUNT]);
            collect(&p, &mut counts);
            out.push(Sample { terms: counts.0.iter().enumerate().filter(|x| *x.1 != 0).map(|(i, &c)| (i as u16, c.clamp(-100, 100) as i8)).collect(), phase: phase(&p) as f32 / 24.0, result });
        }
    }
    out
}

fn score(s: &Sample, w: &[[f32; 2]]) -> f32 {
    let (mut mg, mut eg) = (0.0, 0.0);
    for &(i, c) in s.terms.iter() { let x = w[i as usize]; mg += x[0] * c as f32; eg += x[1] * c as f32; }
    mg * s.phase + eg * (1.0 - s.phase)
}

fn loss(set: &[Sample], w: &[[f32; 2]]) -> f64 {
    set.iter().map(|s| { let q = 1.0 / (1.0 + (-SCALE * score(s, w)).exp()); let q = q.clamp(1e-5, 1.0 - 1e-5); -(s.result * q.ln() + (1.0 - s.result) * (1.0 - q).ln()) as f64 }).sum::<f64>() / set.len() as f64
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let passes: usize = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(400);
    let lines: Vec<&str> = text.lines().collect();
    let threads = 8;
    let mut all: Vec<Sample> = thread::scope(|scope| {
        let jobs: Vec<_> = lines.chunks(lines.len().div_ceil(threads)).enumerate().map(|(i, part)| scope.spawn(move || samples(part, i as u64 + 1))).collect();
        jobs.into_iter().flat_map(|job| job.join().unwrap()).collect()
    });
    // Whole games at the end are kept apart to see whether the weights generalise.
    let held = all.split_off(all.len() * 95 / 100);
    println!("{} games, {} positions to learn from, {} to check", lines.len(), all.len(), held.len());
    let mut w = vec![[0f32; 2]; COUNT];
    for (i, v) in [90.0, 300.0, 310.0, 480.0, 900.0].into_iter().enumerate() { w[MATERIAL + i] = [v; 2]; }
    println!("before: {:.5} / {:.5}", loss(&all, &w), loss(&held, &w));
    let (mut m, mut v) = (vec![[0f32; 2]; COUNT], vec![[0f32; 2]; COUNT]);
    for pass in 1..=passes {
        let weights = &w;
        let parts: Vec<Vec<[f32; 2]>> = thread::scope(|scope| {
            let jobs: Vec<_> = all.chunks(all.len().div_ceil(threads)).map(|part| scope.spawn(move || {
                let mut g = vec![[0f32; 2]; COUNT];
                for s in part {
                    let e = 1.0 / (1.0 + (-SCALE * score(s, weights)).exp()) - s.result;
                    for &(i, c) in s.terms.iter() { let x = e * c as f32; g[i as usize][0] += x * s.phase; g[i as usize][1] += x * (1.0 - s.phase); }
                }
                g
            })).collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        });
        let rate = if pass < passes * 2 / 3 { 4.0 } else { 1.0 };
        for i in 0..COUNT { for k in 0..2 {
            // A light pull to zero (material excepted) keeps rare terms small.
            let pull = if i < SQUARES { 0.0 } else { 1.5e-7 * w[i][k] };
            let g = parts.iter().map(|p| p[i][k]).sum::<f32>() / all.len() as f32 + pull;
            m[i][k] = 0.9 * m[i][k] + 0.1 * g;
            v[i][k] = 0.999 * v[i][k] + 0.001 * g * g;
            let (a, b) = (m[i][k] / (1.0 - 0.9f32.powi(pass as i32)), v[i][k] / (1.0 - 0.999f32.powi(pass as i32)));
            w[i][k] -= rate * a / (b.sqrt() + 1e-8);
        } }
        if pass % (passes / 8).max(1) == 0 { println!("pass {pass}: {:.5} / {:.5}", loss(&all, &w), loss(&held, &w)); }
    }
    // Pawns on squares that cannot occur carry no information.
    for relative in 0..64 { if !(8..56).contains(&relative) { w[SQUARES + relative] = [0.0; 2]; } }
    // Move the average of each table into the material value, then scale so that
    // an average pawn is worth 100.
    let mean = |w: &Vec<[f32; 2]>, from: usize, to: usize, k: usize| w[from..to].iter().map(|x| x[k]).sum::<f32>() / (to - from) as f32;
    for piece in PAWN..=QUEEN {
        let (from, to) = if piece == PAWN { (SQUARES + 8, SQUARES + 56) } else { (SQUARES + piece * 64, SQUARES + piece * 64 + 64) };
        for k in 0..2 { let x = mean(&w, from, to, k); for row in &mut w[from..to] { row[k] -= x; } w[MATERIAL + piece][k] += x; }
    }
    let unit = 100.0 / ((w[MATERIAL][0] + w[MATERIAL][1]) / 2.0);
    let mut out = format!("//! Learned by `tune` from {} positions of {} human games. Do not edit by hand.\nuse crate::eval::COUNT;\n#[rustfmt::skip]\npub static WEIGHTS: [(i16, i16); COUNT] = [\n", all.len(), lines.len());
    for row in w.chunks(8) { out.push_str("    "); for x in row { write!(out, "({},{}),", (x[0] * unit).round() as i16, (x[1] * unit).round() as i16).unwrap(); } out.push('\n'); }
    out += "];\n";
    std::fs::write(&args[2], out).unwrap();
    println!("unit {unit:.3}; material {:?}", (0..5).map(|i| w[i].map(|x| (x * unit).round())).collect::<Vec<_>>());
}
