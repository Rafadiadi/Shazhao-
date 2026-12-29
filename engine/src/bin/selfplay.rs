//! Games of the engine against itself, as training positions:
//!   selfplay out.bin <positions in millions> <threads> <nodes per move> <seed>
//! Stops early when a file named out.bin.stop appears.
use shazhao_engine::{movegen::*, net::Record, play::Random, position::*, search::*};
use std::{fs::OpenOptions, io::Write, path::Path, sync::{atomic::*, Mutex}, thread, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (goal, threads, nodes, seed) = ((a[2].parse::<f64>().unwrap() * 1e6) as usize, a[3].parse::<u64>().unwrap(), a[4].parse::<u64>().unwrap(), a[5].parse::<u64>().unwrap());
    let out = Mutex::new(OpenOptions::new().create(true).append(true).open(&a[1]).unwrap());
    let (kept, games, start) = (AtomicUsize::new(0), AtomicUsize::new(0), Instant::now());
    let stop = format!("{}.stop", a[1]);
    thread::scope(|scope| for t in 0..threads {
        let (out, kept, games, stop) = (&out, &kept, &games, &stop);
        thread::Builder::new().stack_size(16 << 20).spawn_scoped(scope, move || {
            let mut random = Random(seed.wrapping_mul(1_000_003) + t);
            let mut engine = Searcher::new(8);
            while kept.load(Ordering::Relaxed) < goal && !Path::new(stop).exists() {
                let Some((records, _)) = game(&mut engine, &mut random, nodes) else { continue };
                out.lock().unwrap().write_all(Record::bytes(&records)).unwrap();
                let total = kept.fetch_add(records.len(), Ordering::Relaxed) + records.len();
                let n = games.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 20000 == 0 { println!("{n} games, {total} positions, {:.0}/s", total as f64 / start.elapsed().as_secs_f64()); }
            }
        }).unwrap();
    });
    println!("done: {} games, {} positions, {:.0} s", games.load(Ordering::Relaxed), kept.load(Ordering::Relaxed), start.elapsed().as_secs_f64());
}

fn game(engine: &mut Searcher, random: &mut Random, nodes: u64) -> Option<(Vec<Record>, u8)> {
    let (mut p, mut keys) = (Position::start(), Vec::new());
    for _ in 0..8 + (random.next() * 2.0) as usize {
        let moves = legal(&p);
        if moves.is_empty() { return None; }
        keys.push(p.key);
        p = p.play(moves[(random.next() * moves.len() as f64) as usize]).unwrap();
    }
    engine.clear();
    let (mut records, mut sure, mut level) = (Vec::with_capacity(160), 0, 0);
    let result = loop {
        let moves = legal(&p);
        if moves.is_empty() { break if !p.in_check() { 1 } else if p.side == WHITE { 0 } else { 2 }; }
        if p.dead() || p.halfmove >= 100 || keys.len() > 400 || keys.iter().filter(|&&k| k == p.key).count() >= 2 { break 1; }
        let line = engine.search(&p, &keys, Limits { nodes, ..Default::default() }, |_| {});
        let score = if p.side == WHITE { line.score } else { -line.score };
        // Hopelessly unequal openings teach nothing.
        if records.is_empty() && score.abs() > 600 { return None; }
        sure = if score.abs() > 1500 { sure + 1 } else { 0 };
        level = if score.abs() < 8 && keys.len() > 80 { level + 1 } else { 0 };
        if sure >= 6 || score.abs() >= MATE_BOUND { break if score > 0 { 2 } else { 0 }; }
        if level >= 10 { break 1; }
        let m = line.pv[0];
        if !p.in_check() && !p.is_capture(m) && m.promotion() == 0 { records.push(Record::new(&p, score)); }
        keys.push(p.key);
        p = p.play(m).unwrap();
    };
    for r in &mut records { r.result = result; }
    Some((records, result))
}
