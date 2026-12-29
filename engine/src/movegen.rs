//! Move generation.

use crate::{attacks as at, position::*};

pub struct MoveList { pub moves: [Move; 256], pub len: usize }

impl MoveList {
    #[inline(always)]
    pub fn new() -> MoveList { MoveList { moves: [Move::NULL; 256], len: 0 } }
    #[inline(always)]
    fn push(&mut self, from: usize, to: usize, promotion: usize) { self.moves[self.len] = Move::new(from, to, promotion); self.len += 1; }
    pub fn as_slice(&self) -> &[Move] { &self.moves[..self.len] }
}

impl Default for MoveList { fn default() -> Self { Self::new() } }

#[inline(always)]
pub fn bits(mut set: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || (set != 0).then(|| { let square = set.trailing_zeros() as usize; set &= set - 1; square }))
}

/// Pseudo-legal moves; with `noisy` only captures and queen promotions.
pub fn generate(p: &Position, noisy: bool, list: &mut MoveList) {
    let (us, them, occupied) = (p.side, p.side ^ 1, p.occupied());
    let targets = if noisy { p.colours[them] } else { !p.colours[us] };
    let pawns = p.pieces[us][PAWN];
    let (up, last, third) = if us == WHITE { (8i32, 0xffu64 << 56, 0xffu64 << 16) } else { (-8, 0xff, 0xff << 40) };
    let forward = |set: u64| if us == WHITE { set << 8 } else { set >> 8 };
    let single = forward(pawns) & !occupied;
    let double = forward(single & third) & !occupied;
    let mut pawn = |from: usize, to: usize| {
        if 1u64 << to & last != 0 {
            list.push(from, to, QUEEN);
            if !noisy { for piece in [KNIGHT, ROOK, BISHOP] { list.push(from, to, piece); } }
        } else { list.push(from, to, 0); }
    };
    for to in bits(if noisy { single & last } else { single }) { pawn((to as i32 - up) as usize, to); }
    if !noisy { for to in bits(double) { pawn((to as i32 - 2 * up) as usize, to); } }
    let passed = if p.en_passant < 64 { 1u64 << p.en_passant } else { 0 };
    for from in bits(pawns) { for to in bits(at::pawns(1 << from, us == WHITE) & (p.colours[them] | passed)) { pawn(from, to); } }
    for piece in KNIGHT..=KING {
        for from in bits(p.pieces[us][piece]) {
            let set = match piece { KNIGHT => at::KNIGHT[from], BISHOP => at::bishop(from, occupied), ROOK => at::rook(from, occupied), QUEEN => at::queen(from, occupied), _ => at::KING[from] };
            for to in bits(set & targets) { list.push(from, to, 0); }
        }
    }
    if noisy { return; }
    let home = us * 56;
    let (short, long) = (p.castling >> (us * 2) & 1, p.castling >> (us * 2 + 1) & 1);
    if short == 1 && occupied >> home & 0x60 == 0 && !p.attacked(home + 4, them) && !p.attacked(home + 5, them) { list.push(home + 4, home + 6, 0); }
    if long == 1 && occupied >> home & 0x0e == 0 && !p.attacked(home + 4, them) && !p.attacked(home + 3, them) { list.push(home + 4, home + 2, 0); }
}

pub fn legal(p: &Position) -> Vec<Move> {
    let mut list = MoveList::new();
    generate(p, false, &mut list);
    list.as_slice().iter().copied().filter(|&m| p.play(m).is_some()).collect()
}

/// Leaf count of the legal move tree, compared with published numbers in the tests.
pub fn perft(p: &Position, depth: u32) -> u64 {
    if depth == 0 { return 1; }
    let mut list = MoveList::new();
    generate(p, false, &mut list);
    list.as_slice().iter().filter_map(|&m| p.play(m)).map(|next| perft(&next, depth - 1)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perft_matches_published_counts() {
        for (fen, depth, count) in [
            (START, 5, 4_865_609),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4_085_603),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 6, 11_030_083),
            ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 5, 15_833_292),
            ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 4, 2_103_487),
            ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 4, 3_894_594),
        ] {
            assert_eq!(perft(&Position::from_fen(fen).unwrap(), depth), count, "{fen}");
        }
    }

    #[test]
    fn keys_and_fen_survive_random_games() {
        let mut seed = 1u64;
        for _ in 0..200 {
            let mut p = Position::start();
            for _ in 0..120 {
                let moves = legal(&p);
                if moves.is_empty() { break; }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                p = p.play(moves[(seed >> 33) as usize % moves.len()]).unwrap();
                assert_eq!(p.key, p.compute_key());
                assert_eq!(Position::from_fen(&p.fen()).unwrap().key, p.key, "{}", p.fen());
            }
        }
    }

    #[test]
    fn exchanges() {
        let see = |fen: &str, m: &str| { let p = Position::from_fen(fen).unwrap(); let m = legal(&p).into_iter().find(|x| x.to_string() == m).unwrap(); p.see(m) };
        assert_eq!(see("1k1r4/1pp4p/p7/4p3/8/P5P1/1PP4P/2K1R3 w - - 0 1", "e1e5"), 100);
        assert_eq!(see("1k1r3q/1ppn3p/p4b2/4p3/8/P2N2P1/1PP1R1BP/2K1Q3 w - - 0 1", "d3e5"), -220);
    }
}
