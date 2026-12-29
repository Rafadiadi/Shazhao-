//! Opponents for learners. A level sees a limited number of moves ahead and
//! sometimes prefers a slightly or clearly worse move, as people do.

use crate::{movegen::legal, position::*, search::*};
use std::time::Duration;

pub struct Level {
    pub name: &'static str,
    pub about: &'static str,
    /// Measured strength, see docs/kekuatan.md; 0 below the measurable range.
    pub rating: u32,
    depth: i32,
    /// Typical size of its mistakes, in centipawns.
    spread: f64,
    /// Chance to overlook the opponent's answer altogether.
    blind: f64,
}

pub static LEVELS: [Level; 9] = [
    Level { name: "Anak Tangga", about: "Sering lupa menjaga bidaknya. Cocok untuk partai pertamamu.", rating: 0, depth: 1, spread: 170.0, blind: 0.30 },
    Level { name: "Warung Kopi", about: "Suka menangkap yang gratis, tapi jarang memikirkan jawabanmu.", rating: 0, depth: 1, spread: 135.0, blind: 0.22 },
    Level { name: "Teman Kos", about: "Mulai melihat ancaman langsung, masih mudah dijebak.", rating: 0, depth: 1, spread: 100.0, blind: 0.15 },
    Level { name: "Juara Kelas", about: "Lebih jarang memberi bidak gratis. Butuh taktik dua langkah.", rating: 950, depth: 2, spread: 90.0, blind: 0.13 },
    Level { name: "Anak Klub", about: "Paham taktik dasar dan menghukum kesalahan besar.", rating: 1100, depth: 3, spread: 70.0, blind: 0.08 },
    Level { name: "Juara Kota", about: "Rapi dan sabar. Kamu perlu rencana, bukan hanya jebakan.", rating: 1450, depth: 4, spread: 52.0, blind: 0.04 },
    Level { name: "Calon Master", about: "Jarang salah hitung. Kesalahan kecilmu mulai terasa.", rating: 1850, depth: 6, spread: 30.0, blind: 0.0 },
    Level { name: "Master", about: "Menghitung jauh dan hampir tidak memberi apa-apa.", rating: 2300, depth: 8, spread: 14.0, blind: 0.0 },
    Level { name: "Shāzhāo", about: "Engine dengan kekuatan penuh.", rating: 2600, depth: 0, spread: 0.0, blind: 0.0 },
];

pub struct Random(pub u64);
impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `level` counts from 1.
pub fn choose(engine: &mut Searcher, p: &Position, earlier: &[u64], level: usize, seed: u64) -> Option<Move> {
    let moves = legal(p);
    if moves.len() < 2 { return moves.first().copied(); }
    let level = &LEVELS[level.clamp(1, LEVELS.len()) - 1];
    if level.depth == 0 {
        return engine.search(p, earlier, Limits { time: Some(Duration::from_millis(900)), ..Default::default() }, |_| {}).pv.first().copied();
    }
    let mut random = Random(seed);
    let depth = if random.next() < level.blind { 1 } else { level.depth };
    let blind = depth < level.depth || level.depth == 1 && random.next() < level.blind;
    let mut keys = earlier.to_vec();
    keys.push(p.key);
    let mut scored: Vec<(Move, f64)> = if depth >= 4 {
        // Strong levels choose among the best few moves only.
        engine.several(p, earlier, Limits { depth, ..Default::default() }, 6).into_iter().map(|line| (line.pv[0], line.score as f64)).collect()
    } else { moves.into_iter().map(|m| {
        let next = p.play(m).unwrap();
        // Blind: the move looks good on the board, the answer is not considered.
        let score = if blind { -crate::eval::evaluate(&next) } else { -engine.search(&next, &keys, Limits { depth, ..Default::default() }, |_| {}).score };
        (m, score as f64)
    }).collect() };
    let best = scored.iter().map(|x| x.1).fold(f64::MIN, f64::max);
    // Mate in one is on the board: even beginners usually play it.
    if best >= (MATE - 2) as f64 && level.spread < 150.0 { return scored.iter().find(|x| x.1 == best).map(|x| x.0); }
    for x in &mut scored { x.1 = (-(best - x.1).min(3000.0) / level.spread).exp(); }
    let mut pick = random.next() * scored.iter().map(|x| x.1).sum::<f64>();
    for (m, weight) in &scored { pick -= weight; if pick <= 0.0 { return Some(*m); } }
    scored.last().map(|x| x.0)
}
