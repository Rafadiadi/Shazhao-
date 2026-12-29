//! Static evaluation. Every term is "weight times count", so the same code
//! scores positions while playing and collects the counts for `tune`, which
//! learns all weights from the results of human games.

use crate::{attacks as at, movegen::bits, position::*, weights::WEIGHTS};

pub const MATERIAL: usize = 0;
pub const SQUARES: usize = MATERIAL + 5;
pub const KNIGHT_MOVES: usize = SQUARES + 384;
pub const BISHOP_MOVES: usize = KNIGHT_MOVES + 9;
pub const ROOK_MOVES: usize = BISHOP_MOVES + 14;
pub const QUEEN_MOVES: usize = ROOK_MOVES + 15;
pub const PASSED: usize = QUEEN_MOVES + 28;
pub const PASSED_FREE: usize = PASSED + 8;
pub const PASSED_OWN_KING: usize = PASSED_FREE + 8;
pub const PASSED_ENEMY_KING: usize = PASSED_OWN_KING + 8;
pub const CONNECTED: usize = PASSED_ENEMY_KING + 8;
pub const ISOLATED: usize = CONNECTED + 8;
pub const DOUBLED: usize = ISOLATED + 1;
pub const BISHOP_PAIR: usize = DOUBLED + 1;
pub const ROOK_OPEN: usize = BISHOP_PAIR + 1;
pub const ROOK_SEMI: usize = ROOK_OPEN + 1;
pub const SHIELD: usize = ROOK_SEMI + 1;
pub const KING_OPEN: usize = SHIELD + 4;
pub const KING_DANGER: usize = KING_OPEN + 3;
pub const PAWN_THREAT: usize = KING_DANGER + 16;
pub const MINOR_THREAT: usize = PAWN_THREAT + 4;
pub const HANGING: usize = MINOR_THREAT + 2;
pub const TEMPO: usize = HANGING + 1;
pub const COUNT: usize = TEMPO + 1;

pub trait Sink { fn add(&mut self, index: usize, colour: usize, count: i32); }

struct Sum { mg: i32, eg: i32 }

impl Sink for Sum {
    #[inline(always)]
    fn add(&mut self, index: usize, colour: usize, count: i32) {
        let (mg, eg) = WEIGHTS[index];
        let count = if colour == WHITE { count } else { -count };
        self.mg += mg as i32 * count;
        self.eg += eg as i32 * count;
    }
}

/// 24 with all pieces on the board, 0 in pawn endings.
#[inline(always)]
pub fn phase(p: &Position) -> i32 {
    let n = |piece: usize| (p.pieces[0][piece] | p.pieces[1][piece]).count_ones() as i32;
    (n(KNIGHT) + n(BISHOP) + 2 * n(ROOK) + 4 * n(QUEEN)).min(24)
}

const fn front_spans() -> [[u64; 64]; 2] {
    let (mut table, mut square) = ([[0u64; 64]; 2], 0);
    while square < 64 {
        let (file, mut other) = (square % 8, 0);
        while other < 64 {
            let near = file + 1 >= other % 8 && other % 8 + 1 >= file;
            if near && other / 8 > square / 8 { table[0][square] |= 1 << other; }
            if near && other / 8 < square / 8 { table[1][square] |= 1 << other; }
            other += 1;
        }
        square += 1;
    }
    table
}
/// Squares an enemy pawn must not stand on for a pawn to be passed.
pub static FRONT: [[u64; 64]; 2] = front_spans();

#[inline(always)]
fn distance(a: usize, b: usize) -> usize { (a % 8).abs_diff(b % 8).max((a / 8).abs_diff(b / 8)) }

#[inline(always)]
pub fn collect<S: Sink>(p: &Position, s: &mut S) {
    let occupied = p.occupied();
    let pawn_attacks = [at::pawns(p.pieces[0][PAWN], true), at::pawns(p.pieces[1][PAWN], false)];
    let mut all = [pawn_attacks[0] | at::KING[p.king(0)], pawn_attacks[1] | at::KING[p.king(1)]];
    let mut minors = [0u64; 2];
    let mut danger = [0usize; 2];
    s.add(TEMPO, p.side, 1);
    for us in [WHITE, BLACK] {
        let them = us ^ 1;
        let flip = if us == WHITE { 0 } else { 56 };
        let (own_king, enemy_king) = (p.king(us), p.king(them));
        let own_pawns = p.pieces[us][PAWN];
        let enemy_pawns = p.pieces[them][PAWN];
        let ring = at::KING[enemy_king] | 1 << enemy_king;
        let free = !p.colours[us] & !pawn_attacks[them];

        for square in bits(own_pawns) {
            let relative = square ^ flip;
            let (rank, file) = (relative / 8, square % 8);
            s.add(MATERIAL + PAWN, us, 1);
            s.add(SQUARES + relative, us, 1);
            let column = at::FILE_A << file;
            let sides = (column & !at::FILE_A) >> 1 | (column & !at::FILE_H) << 1;
            if own_pawns & sides == 0 { s.add(ISOLATED, us, 1); }
            if own_pawns & column & FRONT[us][square] != 0 { s.add(DOUBLED, us, 1); }
            let beside = (1u64 << square & !at::FILE_A) >> 1 | (1u64 << square & !at::FILE_H) << 1;
            if own_pawns & beside != 0 || pawn_attacks[us] >> square & 1 != 0 { s.add(CONNECTED + rank, us, 1); }
            if FRONT[us][square] & enemy_pawns == 0 && own_pawns & column & FRONT[us][square] == 0 {
                s.add(PASSED + rank, us, 1);
                let stop = if us == WHITE { square + 8 } else { square - 8 };
                if rank >= 3 {
                    s.add(PASSED_OWN_KING + distance(own_king, stop), us, 1);
                    s.add(PASSED_ENEMY_KING + distance(enemy_king, stop), us, 1);
                }
                if occupied >> stop & 1 == 0 { s.add(PASSED_FREE + rank, us, 1); }
            }
        }
        for piece in KNIGHT..=QUEEN {
            for square in bits(p.pieces[us][piece]) {
                s.add(MATERIAL + piece, us, 1);
                s.add(SQUARES + piece * 64 + (square ^ flip), us, 1);
                let (attacks, table) = match piece {
                    KNIGHT => (at::KNIGHT[square], KNIGHT_MOVES),
                    BISHOP => (at::bishop(square, occupied ^ p.pieces[us][QUEEN]), BISHOP_MOVES),
                    ROOK => (at::rook(square, occupied ^ p.pieces[us][QUEEN] ^ p.pieces[us][ROOK]), ROOK_MOVES),
                    _ => (at::queen(square, occupied), QUEEN_MOVES),
                };
                s.add(table + (attacks & free).count_ones() as usize, us, 1);
                all[us] |= attacks;
                if piece <= BISHOP { minors[us] |= attacks; }
                let hits = (attacks & ring).count_ones() as usize;
                if hits > 0 { danger[us] += [0, 2, 2, 3, 5][piece] + hits / 2; }
                if piece == ROOK {
                    let column = at::FILE_A << (square % 8);
                    if own_pawns & column == 0 { s.add(if enemy_pawns & column == 0 { ROOK_OPEN } else { ROOK_SEMI }, us, 1); }
                }
            }
        }
        if p.pieces[us][BISHOP].count_ones() >= 2 { s.add(BISHOP_PAIR, us, 1); }
        s.add(SQUARES + KING * 64 + (own_king ^ flip), us, 1);
        let shelter = at::KING[own_king] | if us == WHITE { at::KING[own_king] << 8 } else { at::KING[own_king] >> 8 };
        s.add(SHIELD + (own_pawns & shelter & FRONT[us][own_king]).count_ones().min(3) as usize, us, 1);
        let mut open = 0;
        for file in (own_king % 8).saturating_sub(1)..=(own_king % 8 + 1).min(7) { if own_pawns & at::FILE_A << file == 0 { open += 1; } }
        if open > 0 { s.add(KING_OPEN + open - 1, us, 1); }
    }
    for us in [WHITE, BLACK] {
        let them = us ^ 1;
        let units = if p.pieces[us][QUEEN] != 0 { danger[us] } else { danger[us] / 2 };
        s.add(KING_DANGER + units.min(15), us, 1);
        for piece in KNIGHT..=QUEEN { s.add(PAWN_THREAT + piece - 1, us, (pawn_attacks[us] & p.pieces[them][piece]).count_ones() as i32); }
        for piece in [ROOK, QUEEN] { s.add(MINOR_THREAT + piece - ROOK, us, (minors[us] & p.pieces[them][piece]).count_ones() as i32); }
        let loose = p.colours[them] & !p.pieces[them][KING] & all[us] & !all[them];
        s.add(HANGING, us, loose.count_ones() as i32);
    }
}

/// Centipawns for the side to move.
pub fn evaluate(p: &Position) -> i32 {
    let mut sum = Sum { mg: 0, eg: 0 };
    collect(p, &mut sum);
    let phase = phase(p);
    let mut score = (sum.mg * phase + sum.eg * (24 - phase)) / 24;
    // Without pawns a small material edge does not win.
    let strong = if score > 0 { WHITE } else { BLACK };
    if p.pieces[strong][PAWN] == 0 {
        let value = |c: usize| (p.pieces[c][KNIGHT] | p.pieces[c][BISHOP]).count_ones() as i32 * 3 + p.pieces[c][ROOK].count_ones() as i32 * 5 + p.pieces[c][QUEEN].count_ones() as i32 * 9;
        if value(strong) - value(strong ^ 1) < 4 { score /= 6; }
    }
    // A lone king is driven to the edge and the strong king comes closer.
    let weak = strong ^ 1;
    if p.colours[weak] == p.pieces[weak][KING] && (p.pieces[strong][ROOK] | p.pieces[strong][QUEEN] != 0 || p.pieces[strong][BISHOP].count_ones() + p.pieces[strong][KNIGHT].count_ones() > 1) {
        let (king, near) = (p.king(weak), p.king(strong));
        let centre = |x: usize| (2 * x as i32 - 7).abs() / 2;
        let push = 20 * (centre(king % 8) + centre(king / 8)) + 10 * (7 - distance(king, near) as i32);
        score += if strong == WHITE { push } else { -push };
    }
    if p.side == WHITE { score } else { -score }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_positions_score_the_same() {
        for (a, b) in [
            ("r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3", "rnbqk2r/pppp1ppp/5n2/2b1p3/4P3/2N5/PPPP1PPP/R1BQKBNR w KQkq - 3 3"),
            ("8/1P3k2/8/3r4/8/2K5/6pp/8 w - - 0 1", "8/6PP/2k5/8/3R4/8/1p3K2/8 b - - 0 1"),
        ] {
            assert_eq!(evaluate(&Position::from_fen(a).unwrap()), evaluate(&Position::from_fen(b).unwrap()), "{a}");
        }
        assert_eq!(evaluate(&Position::start()), WEIGHTS[TEMPO].0 as i32);
    }
}
