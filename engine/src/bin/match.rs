//! Plays test matches between two UCI programs and estimates the difference.
//!   match "<program a>" "<program b>" games.txt <games> <workers> "<go ...>" ["option=value,..." for a] [for b]
//! Openings are the first 8 half-moves of human games; each is played twice.
use shazhao_engine::{movegen::legal, pgn::parse_san, position::*};
use std::{io::{BufRead, BufReader, Write}, process::*, sync::{atomic::*, Mutex}, thread};

struct Engine { child: Child, out: BufReader<ChildStdout> }
impl Engine {
    fn new(command: &str, options: &str) -> Engine {
        let mut words = command.split_whitespace();
        let mut child = Command::new(words.next().unwrap()).args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("program starts");
        let out = BufReader::new(child.stdout.take().unwrap());
        let mut engine = Engine { child, out };
        engine.send("uci"); engine.wait("uciok");
        for option in options.split(',').filter(|x| !x.is_empty()) { let (name, value) = option.split_once('=').unwrap(); engine.send(&format!("setoption name {name} value {value}")); }
        engine.send("isready"); engine.wait("readyok");
        engine
    }
    fn send(&mut self, text: &str) { writeln!(self.child.stdin.as_mut().unwrap(), "{text}").unwrap(); }
    fn wait(&mut self, start: &str) -> String {
        let mut line = String::new();
        loop { line.clear(); if self.out.read_line(&mut line).unwrap() == 0 { panic!("program ended"); } if line.trim_start().starts_with(start) { return line.trim().into(); } }
    }
}
impl Drop for Engine { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

/// 1, 0.5 or 0 for White.
fn game(white: &mut Engine, black: &mut Engine, opening: &[&str], go: &str) -> f64 {
    let (mut p, mut moves, mut keys) = (Position::start(), String::new(), Vec::new());
    for word in opening { let Some(m) = parse_san(&p, word) else { break }; keys.push(p.key); p = p.play(m).unwrap(); moves += &format!(" {m}"); }
    white.send("ucinewgame"); black.send("ucinewgame");
    loop {
        let list = legal(&p);
        if list.is_empty() { return if !p.in_check() { 0.5 } else if p.side == WHITE { 0.0 } else { 1.0 }; }
        if p.dead() || p.halfmove >= 100 || keys.iter().filter(|&&k| k == p.key).count() >= 2 || keys.len() > 400 { return 0.5; }
        let engine = if p.side == WHITE { &mut *white } else { &mut *black };
        engine.send(&format!("position startpos moves{moves}"));
        engine.send(go);
        let answer = engine.wait("bestmove");
        let text = answer.split_whitespace().nth(1).unwrap_or("").to_string();
        let Some(&m) = list.iter().find(|m| m.to_string() == text) else { panic!("illegal move {text} in {}", p.fen()) };
        keys.push(p.key);
        p = p.play(m).unwrap();
        moves += &format!(" {m}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&a[3]).unwrap();
    let openings: Vec<Vec<&str>> = text.lines().step_by(97).map(|l| l.split(' ').skip(1).take(8).collect()).collect();
    let (games, workers): (usize, usize) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let (options_a, options_b) = (a.get(7).cloned().unwrap_or_default(), a.get(8).cloned().unwrap_or_default());
    let (next, tally) = (AtomicUsize::new(0), Mutex::new([0usize; 3]));
    thread::scope(|scope| for _ in 0..workers { scope.spawn(|| {
        let (mut one, mut two) = (Engine::new(&a[1], &options_a), Engine::new(&a[2], &options_b));
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= games { break; }
            let opening = &openings[i / 2 % openings.len()];
            let score = if i % 2 == 0 { game(&mut one, &mut two, opening, &a[6]) } else { 1.0 - game(&mut two, &mut one, opening, &a[6]) };
            tally.lock().unwrap()[(2.0 - score * 2.0) as usize] += 1;
        }
    }); });
    let [w, d, l] = *tally.lock().unwrap();
    let n = (w + d + l) as f64;
    let mean = (w as f64 + d as f64 / 2.0) / n;
    let deviation = ((w as f64 * (1.0 - mean).powi(2) + d as f64 * (0.5 - mean).powi(2) + l as f64 * mean.powi(2)) / n / n).sqrt();
    let elo = |x: f64| -400.0 * (1.0 / x.clamp(0.001, 0.999) - 1.0).log10();
    println!("+{w} ={d} -{l}  score {:.1}%  Elo {:+.0} [{:+.0}, {:+.0}]", mean * 100.0, elo(mean), elo(mean - 1.96 * deviation), elo(mean + 1.96 * deviation));
}
