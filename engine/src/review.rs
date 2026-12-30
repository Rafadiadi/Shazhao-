//! Reviews a finished game: accuracy, the moments that mattered, and one good move.

use crate::{coach::{self, Explanation, Say, Theme}, movegen::legal, pgn::san, position::*, search::*};
use serde::{Deserialize, Serialize};
use std::{sync::{atomic::{AtomicUsize, Ordering}, Mutex}, thread};

/// Winning chances of the side with this score, 0 to 100 (the Lichess curve).
pub fn win(cp: i32) -> f64 { 100.0 / (1.0 + (-0.00368208 * cp.clamp(-1000, 1000) as f64).exp()) }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Moment {
    /// Index of the move in the game.
    pub ply: usize,
    pub fen: String,
    pub played: String,
    pub played_san: String,
    pub best: String,
    pub best_san: String,
    pub loss: f64,
    pub why: Explanation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Good { pub ply: usize, pub fen: String, pub played: String, pub san: String, pub text: Say }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Review {
    /// White's winning chances for the start and after every move.
    pub chances: Vec<f64>,
    /// Winning chances lost by every move.
    pub losses: Vec<f64>,
    pub accuracy: [Option<f64>; 2],
    pub moments: Vec<Moment>,
    pub good: Option<Good>,
}

fn accuracy(w: &[f64]) -> [Option<f64>; 2] {
    let n = w.len() - 1;
    if n < 2 { return [None, None]; }
    let size = (n / 10).clamp(2, 8);
    let spread = |x: &[f64]| { let mean = x.iter().sum::<f64>() / x.len() as f64; (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64).sqrt().clamp(0.5, 12.0) };
    let mut weights = vec![spread(&w[..size.min(w.len())]); size.min(w.len()) - 2];
    weights.extend(w.windows(size).map(spread));
    [0, 1].map(|side| {
        let moves: Vec<(f64, f64)> = (side..n).step_by(2).map(|i| {
            let loss = if side == 0 { w[i] - w[i + 1] } else { w[i + 1] - w[i] };
            let a = if loss <= 0.0 { 100.0 } else { (103.1668100711649 * (-0.04354415386753951 * loss).exp() - 2.166924740191411).clamp(0.0, 100.0) };
            (a, weights[i.min(weights.len() - 1)])
        }).collect();
        if moves.is_empty() { return None; }
        let weighted = moves.iter().map(|x| x.0 * x.1).sum::<f64>() / moves.iter().map(|x| x.1).sum::<f64>();
        let harmonic = moves.len() as f64 / moves.iter().map(|x| 1.0 / x.0.max(1.0)).sum::<f64>();
        Some((weighted + harmonic) / 2.0)
    })
}

/// Runs a job for every index on several threads, each with its own engine.
fn spread<T: Send>(count: usize, workers: usize, progress: &(dyn Fn(f64) + Sync), job: impl Fn(&mut Searcher, usize) -> T + Sync) -> Vec<T> {
    let (next, finished) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let results = Mutex::new((0..count).map(|_| None).collect::<Vec<Option<T>>>());
    thread::scope(|scope| for _ in 0..workers.min(count) {
        thread::Builder::new().stack_size(16 << 20).spawn_scoped(scope, || {
            let mut engine = Searcher::new(8);
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count { break; }
                engine.clear();
                let value = job(&mut engine, i);
                results.lock().unwrap()[i] = Some(value);
                progress((finished.fetch_add(1, Ordering::Relaxed) + 1) as f64 / count as f64);
            }
        }).unwrap();
    });
    results.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect()
}

pub fn workers() -> usize { (thread::available_parallelism().map_or(4, |n| n.get()) / 2).clamp(1, 8) }

/// `player` is the side to coach (0 White, 1 Black); None reviews both.
/// `sharp` puts lost pieces and mates before the quieter mistakes.
pub fn review(start: &Position, moves: &[Move], player: Option<usize>, sharp: bool, nodes: u64, progress: &(dyn Fn(f64) + Sync)) -> Review {
    let mut positions = vec![start.clone()];
    for &m in moves { let Some(next) = positions.last().unwrap().play(m) else { break }; positions.push(next); }
    let moves = &moves[..positions.len() - 1];
    let keys: Vec<u64> = positions.iter().map(|p| p.key).collect();
    let lines = spread(positions.len(), workers(), &|x| progress(x * 0.9), |engine, i| {
        let p = &positions[i];
        if p.dead() || p.halfmove >= 100 || keys[..i].iter().filter(|&&k| k == p.key).count() >= 2 { return Line::default(); }
        engine.search(p, &keys[..i], Limits { nodes, ..Default::default() }, |_| {})
    });
    let mut chances: Vec<f64> = lines.iter().zip(&positions).map(|(line, p)| win(if p.side == WHITE { line.score } else { -line.score })).collect();
    // The move played was available, so a position is worth at least as much to
    // its mover as the position after it.
    for i in (1..chances.len().saturating_sub(1)).rev() {
        chances[i] = if positions[i].side == WHITE { chances[i].max(chances[i + 1]) } else { chances[i].min(chances[i + 1]) };
    }
    let losses: Vec<f64> = (0..moves.len()).map(|i| (if positions[i].side == WHITE { chances[i] - chances[i + 1] } else { chances[i + 1] - chances[i] }).max(0.0)).collect();
    let ours = |i: &usize| player.is_none_or(|side| positions[*i].side == side);
    let mut worst: Vec<usize> = (0..moves.len()).filter(ours).filter(|&i| losses[i] >= 8.0 && lines[i].pv.first().is_some_and(|&m| m != moves[i])).collect();
    worst.sort_by(|&a, &b| losses[b].total_cmp(&losses[a]));
    worst.truncate(if sharp { 8 } else { 3 });
    let mut moments: Vec<Moment> = worst.into_iter().map(|i| {
        let (p, best) = (&positions[i], lines[i].pv[0]);
        Moment { ply: i, fen: p.fen(), played: moves[i].to_string(), played_san: san(p, moves[i]), best: best.to_string(), best_san: san(p, best), loss: losses[i], why: coach::explain(p, moves[i], &lines[i], &lines[i + 1]) }
    }).collect();
    if sharp { moments.sort_by_key(|m| !matches!(m.why.theme, Theme::SkakmatTerlewat | Theme::KenaSkakmat | Theme::BidakGratis | Theme::UntungTerlewat)); }
    moments.truncate(3);
    moments.sort_by_key(|m| m.ply);
    // The good move: the best one, when the second best was clearly worse.
    let candidates: Vec<usize> = (0..moves.len()).filter(ours).filter(|&i| {
        let p = &positions[i];
        let recapture = i > 0 && moves[i - 1].to() == moves[i].to();
        i >= 8 && lines[i].pv.first() == Some(&moves[i]) && !recapture && legal(p).len() > 3 && (15.0..99.0).contains(&win(lines[i].score))
    }).collect();
    let gaps = spread(candidates.len(), workers(), &|x| progress(0.9 + x * 0.1), |engine, k| {
        let i = candidates[k];
        let two = engine.several(&positions[i], &keys[..i], Limits { nodes: nodes / 4, ..Default::default() }, 2);
        if two[0].pv.first() == Some(&moves[i]) { win(two[0].score) - win(two[1].score) } else { 0.0 }
    });
    let good = candidates.iter().zip(&gaps).filter(|x| *x.1 >= 12.0).max_by(|a, b| a.1.total_cmp(b.1)).map(|(&i, _)| Good {
        ply: i, fen: positions[i].fen(), played: moves[i].to_string(), san: san(&positions[i], moves[i]), text: coach::purpose(&positions[i], &lines[i]).1,
    });
    progress(1.0);
    Review { accuracy: accuracy(&chances), chances, losses, moments, good }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Verdict { pub correct: bool, pub best: String, pub best_san: String, pub loss: f64, pub text: Say }

/// Judges an answer to an exercise: any move about as good as the best counts.
pub fn judge(p: &Position, answer: Move, nodes: u64) -> Verdict {
    let mut engine = Searcher::new(16);
    let best = engine.search(p, &[], Limits { nodes, ..Default::default() }, |_| {});
    let next = p.play(answer).unwrap();
    let reply = engine.search(&next, &[p.key], Limits { nodes, ..Default::default() }, |_| {});
    let mated = mate_in(best.score).is_some_and(|n| n > 0);
    let loss = if best.pv.first() == Some(&answer) { 0.0 } else { (win(best.score) - win(-reply.score)).max(0.0) };
    let correct = loss < 4.0 && (!mated || mate_in(-reply.score).is_some_and(|n| n > 0) || legal(&next).is_empty() && next.in_check());
    let text = if correct { coach::purpose(p, &Line { score: -reply.score, pv: std::iter::once(answer).chain(reply.pv).collect(), ..best.clone() }).1 } else { coach::explain(p, answer, &best, &reply).text };
    Verdict { correct, best: best.pv[0].to_string(), best_san: san(p, best.pv[0]), loss, text }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn;

    #[test]
    fn a_lost_queen_is_the_moment() {
        let game = pgn::parse("1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 d6 6. Bg5 h6 7. Bh4 Qd7 8. Nc3 Qg4 9. h3 Qg6 10. Nh2 Qxg2+ 11. Kxg2 O-O 12. Nd5 Nxd5 13. exd5 1-0").unwrap();
        let r = review(&Position::start(), &game.moves, Some(BLACK), false, 40_000, &|_| {});
        assert_eq!(r.chances.len(), 26);
        let m = r.moments.iter().find(|m| m.played_san == "Qxg2+").expect("the queen loss is found");
        assert_eq!(m.why.theme, coach::Theme::BidakGratis, "{:?}", m.why);
        let [white, black] = r.accuracy.map(|x| x.unwrap());
        assert!(white > black, "{white} {black}");
    }

    #[test]
    fn other_good_answers_count() {
        let p = Position::from_fen("6k1/5ppp/8/8/8/8/5PPP/3RR1K1 w - - 0 1").unwrap();
        for (m, ok) in [("d1d8", true), ("e1e8", true), ("h2h3", false)] {
            let m = legal(&p).into_iter().find(|x| x.to_string() == m).unwrap();
            assert_eq!(judge(&p, m, 20_000).correct, ok);
        }
    }
}
