//! UCI front end, so that other programs and test matches can use the engine.
use shazhao_engine::{movegen, play, position::*, search::*};
use std::{io::BufRead, sync::{atomic::{AtomicBool, Ordering}, Arc}, thread, time::Duration};

fn main() {
    let mut searcher = Some(Searcher::new(32));
    let (mut p, mut keys) = (Position::start(), Vec::<u64>::new());
    let stop = Arc::new(AtomicBool::new(false));
    let mut running: Option<thread::JoinHandle<Searcher>> = None;
    let mut level = 0;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let words: Vec<&str> = line.split_whitespace().collect();
        let after = |name: &str| words.iter().position(|w| *w == name).and_then(|i| words.get(i + 1)).and_then(|w| w.parse::<i64>().ok());
        if matches!(words.first(), Some(&("stop" | "quit"))) { stop.store(true, Ordering::Relaxed); }
        if !matches!(words.first(), Some(&"isready")) { if let Some(handle) = running.take() { searcher = handle.join().ok(); } }
        match words.first().copied() {
            Some("uci") => println!("id name Shazhao {}\nid author Cendo Crescendo\noption name Hash type spin default 32 min 1 max 1024\noption name Threads type spin default 1 min 1 max 64\noption name Level type spin default 0 min 0 max 9\nuciok", env!("CARGO_PKG_VERSION")),
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => searcher.as_mut().unwrap().clear(),
            Some("setoption") => {
                if line.contains("name Hash") { if let Some(size) = after("value") { searcher = Some(Searcher::new(size.clamp(1, 1024) as usize)); } }
                if line.contains("name Threads") { searcher.as_mut().unwrap().threads(after("value").unwrap_or(1).clamp(1, 64) as usize); }
                if line.contains("name Level") { level = after("value").unwrap_or(0).clamp(0, 9) as usize; }
            }
            Some("position") => {
                let moves = words.iter().position(|w| *w == "moves").unwrap_or(words.len());
                let fen = if words.get(1) == Some(&"fen") { words[2..moves].join(" ") } else { START.into() };
                let Ok(start) = Position::from_fen(&fen) else { println!("info string bad position"); continue };
                p = start;
                keys.clear();
                for text in words.iter().skip(moves + 1) {
                    let Some(m) = movegen::legal(&p).into_iter().find(|m| m.to_string() == *text) else { println!("info string bad move {text}"); break };
                    keys.push(p.key);
                    p = p.play(m).unwrap();
                }
            }
            Some("perft") => println!("{}", movegen::perft(&p, words[1].parse().unwrap_or(1))),
            Some("go") => {
                let mut limits = Limits { depth: after("depth").unwrap_or(0) as i32, nodes: after("nodes").unwrap_or(0) as u64, time: after("movetime").map(|x| Duration::from_millis(x as u64)), stop: Some(stop.clone()) };
                let (clock, bonus) = if p.side == WHITE { ("wtime", "winc") } else { ("btime", "binc") };
                if let Some(left) = after(clock) {
                    let share = left / after("movestogo").unwrap_or(25).clamp(2, 40) + after(bonus).unwrap_or(0) * 3 / 4;
                    limits.time = Some(Duration::from_millis(share.min(left - 50).max(5) as u64));
                }
                stop.store(false, Ordering::Relaxed);
                let (mut engine, p, keys) = (searcher.take().unwrap(), p.clone(), keys.clone());
                running = Some(thread::Builder::new().stack_size(32 << 20).spawn(move || {
                    let start = std::time::Instant::now();
                    if level > 0 {
                        let m = play::choose(&mut engine, &p, &keys, level, start.elapsed().subsec_nanos() as u64 ^ p.key ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_nanos() as u64), None);
                        println!("bestmove {}", m.map_or("0000".into(), |m| m.to_string()));
                        return engine;
                    }
                    let line = engine.search(&p, &keys, limits, |line| {
                        let ms = start.elapsed().as_millis().max(1) as u64;
                        let score = mate_in(line.score).map_or(format!("cp {}", line.score), |n| format!("mate {n}"));
                        let pv: Vec<String> = line.pv.iter().map(|m| m.to_string()).collect();
                        println!("info depth {} score {score} nodes {} nps {} time {ms} pv {}", line.depth, line.nodes, line.nodes * 1000 / ms, pv.join(" "));
                    });
                    println!("bestmove {}", line.pv.first().map_or("0000".into(), |m| m.to_string()));
                    engine
                }).unwrap());
            }
            Some("quit") => break,
            _ => {}
        }
    }
    stop.store(true, Ordering::Relaxed);
    if let Some(handle) = running { let _ = handle.join(); }
}
