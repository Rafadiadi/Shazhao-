//! Iterative deepening alpha-beta search with a transposition table.

use crate::{eval, movegen::*, net::{net, Hidden, Net}, position::*};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc}, time::{Duration, Instant}};

pub const MATE: i32 = 30000;
pub const MATE_BOUND: i32 = MATE - 256;
const INFINITE: i32 = 31000;
const MAX_PLY: usize = 100;

#[derive(Clone, Copy, Default)]
struct Entry { best: Move, score: i16, eval: i16, depth: i8, bound: u8 }

/// Shared by all threads without locks: the key is stored mixed with the data,
/// so a half-written entry is not recognised.
struct Table(Vec<[AtomicU64; 2]>);
impl Table {
    fn new(megabytes: usize) -> Table { Table((0..((megabytes << 20) / 16).max(1024)).map(|_| Default::default()).collect()) }
    #[inline(always)]
    fn slot(&self, key: u64) -> &[AtomicU64; 2] { &self.0[((key as u128 * self.0.len() as u128) >> 64) as usize] }
    #[inline(always)]
    fn read(&self, key: u64) -> Option<Entry> {
        let slot = self.slot(key);
        let x = slot[1].load(Ordering::Relaxed);
        if x == 0 || slot[0].load(Ordering::Relaxed) ^ x != key { return None; }
        Some(Entry { best: Move(x as u16), score: (x >> 16) as i16, eval: (x >> 32) as i16, depth: (x >> 48) as i8, bound: (x >> 56) as u8 })
    }
    #[inline(always)]
    fn write(&self, key: u64, e: Entry) {
        let x = e.best.0 as u64 | (e.score as u16 as u64) << 16 | (e.eval as u16 as u64) << 32 | (e.depth as u8 as u64) << 48 | (e.bound as u64) << 56;
        let slot = self.slot(key);
        slot[0].store(key ^ x, Ordering::Relaxed);
        slot[1].store(x, Ordering::Relaxed);
    }
    fn clear(&self) { for slot in &self.0 { slot[0].store(0, Ordering::Relaxed); slot[1].store(0, Ordering::Relaxed); } }
}
const EXACT: u8 = 1;
const LOWER: u8 = 2;
const UPPER: u8 = 3;

#[derive(Clone, Default)]
pub struct Limits { pub depth: i32, pub nodes: u64, pub time: Option<Duration>, pub stop: Option<Arc<AtomicBool>> }

#[derive(Clone, Debug, Default)]
pub struct Line { pub score: i32, pub depth: i32, pub nodes: u64, pub pv: Vec<Move> }

pub struct Searcher {
    table: Arc<Table>,
    helpers: Vec<Searcher>,
    net: Option<&'static Net>,
    /// The network's hidden layer along the current line.
    hidden: Vec<Hidden>,
    history: Box<[[[i32; 64]; 12]; 2]>,
    /// How well a move did as an answer to the move one or two plies earlier.
    follow: Vec<[i16; 768]>,
    /// How far the evaluation was off in positions with these pawns.
    correction: Box<[[i32; 16384]; 2]>,
    killers: [[Move; 2]; MAX_PLY + 2],
    /// Piece and target square of the moves on the way here (768: none).
    path: [usize; MAX_PLY + 4],
    evals: [i32; MAX_PLY + 4],
    skip: [Move; MAX_PLY + 2],
    keys: Vec<u64>,
    root: usize,
    pub nodes: u64,
    limits: Limits,
    start: Instant,
    stopped: bool,
    pv: Vec<Vec<Move>>,
    reductions: Box<[[i32; 64]; 64]>,
    excluded: Vec<Move>,
}

impl Searcher {
    pub fn new(megabytes: usize) -> Searcher { Searcher::sharing(Arc::new(Table::new(megabytes))) }

    fn sharing(table: Arc<Table>) -> Searcher {
        let mut reductions = Box::new([[0; 64]; 64]);
        for d in 1..64 { for m in 1..64 { reductions[d][m] = (0.8 + (d as f64).ln() * (m as f64).ln() / 2.3) as i32; } }
        Searcher { table, helpers: Vec::new(), net: net(), hidden: vec![Hidden::default(); if net().is_some() { MAX_PLY + 3 } else { 0 }], follow: vec![[0; 768]; 769], correction: Box::new([[0; 16384]; 2]), path: [768; MAX_PLY + 4], evals: [0; MAX_PLY + 4], skip: [Move::NULL; MAX_PLY + 2], history: Box::new([[[0; 64]; 12]; 2]), killers: [[Move::NULL; 2]; MAX_PLY + 2], keys: Vec::new(), root: 0, nodes: 0,
            limits: Limits::default(), start: Instant::now(), stopped: false, pv: vec![Vec::new(); MAX_PLY + 2], reductions, excluded: Vec::new() }
    }

    pub fn clear(&mut self) { self.table.clear(); self.forget(); for helper in &mut self.helpers { helper.forget(); } }
    fn forget(&mut self) { *self.history = [[[0; 64]; 12]; 2]; self.follow.fill([0; 768]); *self.correction = [[0; 16384]; 2]; }

    /// Lets several threads search together; they help each other through the table.
    pub fn threads(&mut self, count: usize) { self.helpers = (1..count.max(1)).map(|_| Searcher::sharing(self.table.clone())).collect(); }

    /// `earlier` holds the keys of the game so far, for repetitions.
    pub fn search(&mut self, p: &Position, earlier: &[u64], limits: Limits, report: impl FnMut(&Line)) -> Line {
        if self.helpers.is_empty() || limits.depth > 0 { return self.alone(p, earlier, limits, 1, report); }
        let done = Arc::new(AtomicBool::new(false));
        let mut helpers = std::mem::take(&mut self.helpers);
        let line = std::thread::scope(|scope| {
            for (i, helper) in helpers.iter_mut().enumerate() {
                helper.excluded = self.excluded.clone();
                let limits = Limits { depth: 0, nodes: 0, time: None, stop: Some(done.clone()) };
                std::thread::Builder::new().stack_size(16 << 20).spawn_scoped(scope, move || helper.alone(p, earlier, limits, 1 + i as i32 % 2, |_| {})).unwrap();
            }
            let line = self.alone(p, earlier, limits, 1, report);
            done.store(true, Ordering::Relaxed);
            line
        });
        self.helpers = helpers;
        line
    }

    fn alone(&mut self, p: &Position, earlier: &[u64], limits: Limits, first: i32, mut report: impl FnMut(&Line)) -> Line {
        self.keys = earlier.to_vec();
        self.keys.push(p.key);
        self.root = self.keys.len() - 1;
        self.nodes = 0;
        self.limits = limits;
        self.start = Instant::now();
        self.stopped = false;
        self.killers = [[Move::NULL; 2]; MAX_PLY + 2];
        self.path = [768; MAX_PLY + 4];
        self.skip = [Move::NULL; MAX_PLY + 2];
        for side in self.history.iter_mut() { for piece in side { for x in piece { *x /= 4; } } }
        let moves: Vec<Move> = legal(p).into_iter().filter(|m| !self.excluded.contains(m)).collect();
        let mut best = Line::default();
        if moves.is_empty() { best.score = if p.in_check() { -MATE } else { 0 }; return best; }
        best.pv = vec![moves[0]];
        best.score = self.evaluate(p, 0);
        let deepest = if self.limits.depth > 0 { self.limits.depth.min(64) } else { 64 };
        for depth in first..=deepest {
            let (mut window, mut alpha, mut beta) = (25, -INFINITE, INFINITE);
            if depth >= 5 && best.score.abs() < MATE_BOUND { alpha = best.score - window; beta = best.score + window; }
            let score = loop {
                let score = self.node(p, depth, 0, alpha, beta, true);
                if self.stopped { break score; }
                window *= 3;
                if score <= alpha { alpha = (score - window).max(-INFINITE); } else if score >= beta { beta = (score + window).min(INFINITE); } else { break score; }
            };
            if self.stopped { break; }
            best = Line { score, depth, nodes: self.nodes, pv: self.pv[0].clone() };
            report(&best);
            if moves.len() == 1 && depth >= 6 && self.limits.time.is_some() { break; }
            if score.abs() >= MATE_BOUND && MATE - score.abs() <= depth { break; }
            if self.limits.time.is_some_and(|time| self.start.elapsed() > time * 55 / 100) { break; }
        }
        best.nodes = self.nodes;
        best
    }

    /// The best `count` moves, each with its own line, best first.
    pub fn several(&mut self, p: &Position, earlier: &[u64], limits: Limits, count: usize) -> Vec<Line> {
        let mut lines = Vec::new();
        self.excluded.clear();
        for _ in 0..count.min(legal(p).len()) {
            let line = self.search(p, earlier, limits.clone(), |_| {});
            self.excluded.push(line.pv[0]);
            lines.push(line);
        }
        self.excluded.clear();
        lines
    }

    #[inline(always)]
    fn over(&mut self) -> bool {
        if self.nodes & 1023 == 0 {
            if self.limits.nodes > 0 && self.nodes >= self.limits.nodes { self.stopped = true; }
            if self.limits.time.is_some_and(|time| self.start.elapsed() >= time) { self.stopped = true; }
            if self.limits.stop.as_ref().is_some_and(|stop| stop.load(Ordering::Relaxed)) { self.stopped = true; }
        }
        self.stopped
    }

    fn drawn(&self, p: &Position) -> bool {
        if p.halfmove >= 100 || p.dead() { return true; }
        // One repetition inside the search is enough; before the root it takes two.
        let (mut back, end, mut seen) = (4, p.halfmove as usize, 0);
        while back <= end && back < self.keys.len() {
            let at = self.keys.len() - 1 - back;
            if self.keys[at] == p.key { seen += 1; if at >= self.root || seen == 2 { return true; } }
            back += 2;
        }
        false
    }

    fn node(&mut self, p: &Position, mut depth: i32, ply: usize, mut alpha: i32, mut beta: i32, null_allowed: bool) -> i32 {
        self.pv[ply].clear();
        if ply > 0 {
            if self.drawn(p) { return 0; }
            alpha = alpha.max(-MATE + ply as i32);
            beta = beta.min(MATE - ply as i32 - 1);
            if alpha >= beta { return alpha; }
        }
        let check = p.in_check();
        if check { depth += 1; }
        if depth <= 0 || ply >= MAX_PLY { return self.quiet(p, ply, alpha, beta); }
        self.nodes += 1;
        if self.over() { return 0; }
        let pv_node = beta - alpha > 1;
        let skipped = self.skip[ply];
        let found = if skipped == Move::NULL { self.table.read(p.key) } else { None };
        let (hit, entry) = (found.is_some(), found.unwrap_or_default());
        let known = entry.best;
        if hit && !pv_node && ply > 0 && entry.depth as i32 >= depth {
            let score = from_table(entry.score as i32, ply);
            if entry.bound == EXACT || entry.bound == LOWER && score >= beta || entry.bound == UPPER && score <= alpha { return score; }
        }
        let raw = if check { 0 } else if hit { entry.eval as i32 } else { self.evaluate(p, ply) };
        let pawns = pawn_slot(p);
        let mut still = if check { -INFINITE } else { raw + self.correction[p.side][pawns] / 256 };
        self.evals[ply] = still;
        let improving = !check && ply >= 2 && still > self.evals[ply - 2];
        let trusted = still;
        // A searched score says more than the evaluation, where its bound allows.
        if hit && !check && entry.score.unsigned_abs() < MATE_BOUND as u16 {
            let score = entry.score as i32;
            if entry.bound == EXACT || entry.bound == LOWER && score > still || entry.bound == UPPER && score < still { still = score; }
        }
        if !pv_node && !check && skipped == Move::NULL && beta.abs() < MATE_BOUND {
            if depth <= 8 && still - 75 * (depth - improving as i32) >= beta { return (still + beta) / 2; }
            if depth <= 3 && still + 150 + 180 * depth < alpha {
                let score = self.quiet(p, ply, alpha, beta);
                if score <= alpha || self.stopped { return score; }
            }
            let pieces = p.colours[p.side] & !p.pieces[p.side][PAWN] & !p.pieces[p.side][KING];
            // With a single piece left, having to move can be the problem itself.
            if null_allowed && depth >= 3 && still >= beta && pieces.count_ones() >= 2 {
                let next = p.play_null();
                self.keys.push(next.key);
                self.path[ply + 2] = 768;
                let score = -self.node(&next, depth - 4 - depth / 4 - ((still - beta) / 200).min(2), ply + 1, -beta, -beta + 1, false);
                self.keys.pop();
                if self.stopped { return 0; }
                if score >= beta { return if score >= MATE_BOUND { beta } else { score }; }
            }
        }
        if known == Move::NULL && depth >= 5 && skipped == Move::NULL { depth -= 1; }

        // When every other move is clearly worse, the known move is worth a deeper look.
        let mut extend = 0;
        if ply > 0 && depth >= 8 && known != Move::NULL && entry.depth as i32 >= depth - 3 && entry.bound != UPPER && entry.score.unsigned_abs() < MATE_BOUND as u16 && ply < 60 {
            let target = entry.score as i32 - 2 * depth;
            self.skip[ply] = known;
            let score = self.node(p, (depth - 1) / 2, ply, target - 1, target, false);
            self.skip[ply] = Move::NULL;
            if self.stopped { return 0; }
            if score < target { extend = 1; } else if target >= beta { return target; } else if entry.score as i32 >= beta { extend = -1; }
        }

        let mut list = MoveList::new();
        generate(p, false, &mut list);
        let mut order = [0i32; 256];
        for i in 0..list.len { order[i] = self.rank(p, list.moves[i], known, ply); }
        let (first_alpha, mut best, mut best_move, mut played) = (alpha, -INFINITE, Move::NULL, 0);
        let mut tried = [Move::NULL; 64];
        for i in 0..list.len {
            let pick = (i..list.len).max_by_key(|&j| (order[j], std::cmp::Reverse(j))).unwrap();
            order.swap(i, pick);
            list.moves.swap(i, pick);
            let m = list.moves[i];
            if m == skipped && m != Move::NULL || ply == 0 && self.excluded.contains(&m) { continue; }
            let quiet = !p.is_capture(m) && m.promotion() == 0;
            let piece_to = p.board[m.from()] as usize * 64 + m.to();
            let record = if quiet { self.record(p, m, ply) } else { 0 };
            let hopeless = !pv_node && !check && best > -MATE_BOUND && ply > 0
                && (quiet && depth <= 8 && played >= ((4 + depth * depth) / (2 - improving as i32)) as usize
                    || quiet && depth <= 5 && record < -3000 * depth
                    || quiet && depth <= 7 && trusted + 100 + 90 * depth <= alpha
                    || depth <= 7 && order[i] < 900_000 && p.see(m) < if quiet { -50 * depth } else { -90 * depth });
            let Some(next) = p.play(m) else { continue };
            // A check may be the start of a mate, however bad it looks.
            let checks = next.in_check();
            if hopeless && !checks { continue; }
            played += 1;
            self.keys.push(next.key);
            self.path[ply + 2] = piece_to;
            let deeper = depth - 1 + if m == known { extend } else { 0 };
            let mut score = 0;
            let mut full = pv_node && played == 1;
            if !full {
                let mut reduced = 0;
                if depth >= 3 && played > 1 + pv_node as usize && quiet {
                    reduced = self.reductions[depth.min(63) as usize][played.min(63)];
                    if pv_node { reduced -= 1; }
                    if check || checks { reduced -= 1; }
                    if !improving { reduced += 1; }
                    if !pv_node && entry.bound == LOWER { reduced += 1; }
                    if self.killers[ply].contains(&m) { reduced -= 1; }
                    reduced -= (record / 8000).clamp(-2, 2);
                    reduced = reduced.clamp(0, depth - 2);
                }
                score = -self.node(&next, deeper - reduced, ply + 1, -alpha - 1, -alpha, true);
                if reduced > 0 && score > alpha { score = -self.node(&next, deeper, ply + 1, -alpha - 1, -alpha, true); }
                full = pv_node && score > alpha && score < beta;
            }
            if full { score = -self.node(&next, deeper, ply + 1, -beta, -alpha, true); }
            self.keys.pop();
            if self.stopped { return 0; }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = m;
                    let (head, tail) = self.pv.split_at_mut(ply + 1);
                    head[ply].clear();
                    head[ply].push(m);
                    head[ply].extend_from_slice(&tail[0]);
                    if score >= beta {
                        if quiet {
                            if self.killers[ply][0] != m { self.killers[ply][1] = self.killers[ply][0]; self.killers[ply][0] = m; }
                            let bonus = (depth * depth * 16).min(1600);
                            self.learn(p, m, ply, bonus);
                            for &other in &tried[..(played - 1).min(64)] { if other != Move::NULL { self.learn(p, other, ply, -bonus); } }
                        }
                        break;
                    }
                }
            }
            if played <= 64 { tried[played - 1] = if quiet { m } else { Move::NULL }; }
        }
        if played == 0 && best == -INFINITE { return if skipped != Move::NULL { alpha } else if check { -MATE + ply as i32 } else { 0 }; }
        if skipped == Move::NULL && (ply > 0 || self.excluded.is_empty()) {
            let bound = if best >= beta { LOWER } else if best > first_alpha { EXACT } else { UPPER };
            let kept = if best_move == Move::NULL { known } else { best_move };
            self.table.write(p.key, Entry { best: kept, score: to_table(best, ply) as i16, eval: raw as i16, depth: depth.clamp(0, 127) as i8, bound });
            let calm = best_move == Move::NULL || !p.is_capture(best_move);
            if !check && calm && best.abs() < MATE_BOUND && !(bound == LOWER && best <= trusted) && !(bound == UPPER && best >= trusted) {
                let (value, weight) = (&mut self.correction[p.side][pawns], (depth + 1).min(16));
                *value = ((*value * (256 - weight) + (best - raw).clamp(-128, 128) * 256 * weight) / 256).clamp(-96 * 256, 96 * 256);
            }
        }
        best
    }

    /// Centipawns for the side to move, from the network when there is one.
    #[inline(always)]
    fn evaluate(&mut self, p: &Position, ply: usize) -> i32 {
        let Some(net) = self.net else { return eval::evaluate(p) };
        let (before, now) = self.hidden.split_at_mut(ply + 1);
        net.evaluate(p, &before[ply], &mut now[0])
    }

    fn learn(&mut self, p: &Position, m: Move, ply: usize, bonus: i32) {
        let piece = p.board[m.from()] as usize;
        let value = &mut self.history[p.side][piece][m.to()];
        *value += bonus - *value * bonus.abs() / 16384;
        for back in [self.path[ply + 1], self.path[ply]] {
            if back == 768 { continue; }
            let value = &mut self.follow[back][piece * 64 + m.to()];
            *value += (bonus - *value as i32 * bonus.abs() / 16384) as i16;
        }
    }

    /// Everything learned about a quiet move here.
    #[inline(always)]
    fn record(&self, p: &Position, m: Move, ply: usize) -> i32 {
        let (piece, to) = (p.board[m.from()] as usize, m.to());
        self.history[p.side][piece][to] + self.follow[self.path[ply + 1]][piece * 64 + to] as i32 + self.follow[self.path[ply]][piece * 64 + to] as i32
    }

    #[inline(always)]
    fn rank(&self, p: &Position, m: Move, known: Move, ply: usize) -> i32 {
        if m == known { return 2_000_000; }
        if p.is_capture(m) || m.promotion() == QUEEN {
            let victim = if p.board[m.to()] == NONE { PAWN as i32 } else { (p.board[m.to()] % 6) as i32 };
            let value = victim * 16 - (p.board[m.from()] % 6) as i32 + if m.promotion() == QUEEN { 64 } else { 0 };
            return if p.see(m) >= 0 { 1_000_000 + value } else { -100_000 + value };
        }
        if self.killers[ply][0] == m { return 900_002; }
        if self.killers[ply][1] == m { return 900_001; }
        self.record(p, m, ply)
    }

    /// Captures only, so that the evaluation is never taken in the middle of an exchange.
    fn quiet(&mut self, p: &Position, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        self.pv[ply].clear();
        self.nodes += 1;
        if self.over() { return 0; }
        if ply >= MAX_PLY { return self.evaluate(p, ply); }
        if p.dead() { return 0; }
        let found = self.table.read(p.key);
        if let Some(e) = found.filter(|_| beta - alpha == 1) {
            let score = from_table(e.score as i32, ply);
            if e.bound == EXACT || e.bound == LOWER && score >= beta || e.bound == UPPER && score <= alpha { return score; }
        }
        let check = p.in_check();
        let mut best = -MATE + ply as i32;
        let (mut raw, first_alpha, mut best_move) = (0, alpha, Move::NULL);
        if !check {
            raw = match found { Some(e) => e.eval as i32, None => self.evaluate(p, ply) };
            best = raw + self.correction[p.side][pawn_slot(p)] / 256;
            if best >= beta { return best; }
            alpha = alpha.max(best);
        }
        let still = best;
        let mut list = MoveList::new();
        generate(p, !check, &mut list);
        let mut order = [0i32; 256];
        for i in 0..list.len {
            let m = list.moves[i];
            order[i] = if found.is_some_and(|e| e.best == m) { 1_000_000 } else if p.board[m.to()] != NONE { (p.board[m.to()] % 6) as i32 * 16 - (p.board[m.from()] % 6) as i32 + 100 } else { self.history[p.side][p.board[m.from()] as usize][m.to()] / 256 };
        }
        for i in 0..list.len {
            let pick = (i..list.len).max_by_key(|&j| (order[j], std::cmp::Reverse(j))).unwrap();
            order.swap(i, pick);
            list.moves.swap(i, pick);
            let m = list.moves[i];
            if !check {
                const GAIN: [i32; 7] = [120, 340, 350, 550, 1000, 0, 120];
                let victim = if p.board[m.to()] == NONE { 6 } else { (p.board[m.to()] % 6) as usize };
                if m.promotion() == 0 && still + GAIN[victim] + 150 < alpha { continue; }
                if p.see(m) < 0 { continue; }
            }
            let Some(next) = p.play(m) else { continue };
            let score = -self.quiet(&next, ply + 1, -beta, -alpha);
            if self.stopped { return 0; }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = m;
                    let (head, tail) = self.pv.split_at_mut(ply + 1);
                    head[ply].clear();
                    head[ply].push(m);
                    head[ply].extend_from_slice(&tail[0]);
                    if score >= beta { break; }
                }
            }
        }
        if found.is_none_or(|e| e.depth <= 0) {
            let bound = if best >= beta { LOWER } else if best > first_alpha { EXACT } else { UPPER };
            self.table.write(p.key, Entry { best: best_move, score: to_table(best, ply) as i16, eval: raw as i16, depth: 0, bound });
        }
        best
    }
}

#[inline(always)]
fn pawn_slot(p: &Position) -> usize { ((p.pieces[0][PAWN].wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ p.pieces[1][PAWN].wrapping_mul(0xc2b2_ae3d_27d4_eb4f)) >> 50) as usize }

#[inline(always)]
fn to_table(score: i32, ply: usize) -> i32 { if score >= MATE_BOUND { score + ply as i32 } else if score <= -MATE_BOUND { score - ply as i32 } else { score } }
#[inline(always)]
fn from_table(score: i32, ply: usize) -> i32 { if score >= MATE_BOUND { score - ply as i32 } else if score <= -MATE_BOUND { score + ply as i32 } else { score } }

/// Moves to mate for a mate score: positive when the side to move wins.
pub fn mate_in(score: i32) -> Option<i32> {
    if score >= MATE_BOUND { Some((MATE - score + 1) / 2) } else if score <= -MATE_BOUND { Some(-(MATE + score + 1) / 2) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best(fen: &str, depth: i32) -> Line { Searcher::new(16).search(&Position::from_fen(fen).unwrap(), &[], Limits { depth, ..Default::default() }, |_| {}) }

    #[test]
    fn finds_mates() {
        for (fen, moves) in [("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", 1), ("r1bq2r1/b4pk1/p1pp1p2/1p2pP2/1P2P1PB/3P4/1PPQ2P1/R3K2R w - - 0 1", 2), ("kbK5/pp6/1P6/8/8/8/8/R7 w - - 0 1", 2), ("r5rk/5p1p/5R2/4B3/8/8/7P/7K w - - 0 1", 3)] {
            assert_eq!(mate_in(best(fen, 14).score), Some(moves), "{fen}");
        }
    }

    #[test]
    fn stalemate_and_repetition_are_draws() {
        assert_eq!(best("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 4).score, 0);
        // Behind by a queen, the rook gives perpetual check.
        let line = best("7k/8/8/8/8/8/q7/2K5 w - - 0 1", 6);
        assert!(line.score < -300);
    }

    #[test]
    fn a_node_limit_is_kept() {
        let line = Searcher::new(4).search(&Position::start(), &[], Limits { nodes: 20000, ..Default::default() }, |_| {});
        assert!(line.nodes <= 21024 && !line.pv.is_empty());
    }
}

#[cfg(test)]
mod net_tests {
    use crate::{movegen::legal, net::*, play::Random, position::*};

    #[test]
    fn a_changed_layer_equals_a_fresh_one() {
        let mut random = Random(5);
        let bytes: Vec<u8> = (0..SIZE / 2).flat_map(|i| if i < (768 * HIDDEN + HIDDEN) { ((random.next() * 200.0) as i16 - 90).to_le_bytes() } else if i < (SIZE - 32) / 2 { ((random.next() * 200.0) as i16 - 100).to_le_bytes() } else { [0, 0] }).collect();
        let net = parse(&bytes).unwrap();
        let mut before = Hidden::default();
        for _ in 0..30 {
            let mut p = Position::start();
            for _ in 0..80 {
                let (mut a, mut b) = (Hidden::default(), Hidden::default());
                assert_eq!(net.evaluate(&p, &before, &mut a), net.evaluate(&p, &Hidden::default(), &mut b), "{}", p.fen());
                before = a;
                let moves = legal(&p);
                if moves.is_empty() { break; }
                p = p.play(moves[(random.next() * moves.len() as f64) as usize]).unwrap();
            }
        }
    }
}
