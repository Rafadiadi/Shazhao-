//! Attack sets on 64-bit boards. Square 0 is a1, 63 is h8.

pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_H: u64 = FILE_A << 7;
pub const RANK_1: u64 = 0xff;

const fn step(square: usize, moves: [(i8, i8); 8]) -> u64 {
    let (file, rank) = ((square % 8) as i8, (square / 8) as i8);
    let (mut set, mut i) = (0u64, 0);
    while i < 8 {
        let (f, r) = (file + moves[i].0, rank + moves[i].1);
        if f >= 0 && f < 8 && r >= 0 && r < 8 {
            set |= 1 << (r * 8 + f);
        }
        i += 1;
    }
    set
}

const fn steps(moves: [(i8, i8); 8]) -> [u64; 64] {
    let (mut table, mut square) = ([0; 64], 0);
    while square < 64 {
        table[square] = step(square, moves);
        square += 1;
    }
    table
}

pub static KNIGHT: [u64; 64] = steps([(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)]);
pub static KING: [u64; 64] = steps([(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)]);

/// File, rank, diagonal and anti-diagonal through each square, without the square.
static LINES: [[u64; 4]; 64] = {
    let (mut table, mut square) = ([[0; 4]; 64], 0);
    while square < 64 {
        let (file, rank) = ((square % 8) as i32, (square / 8) as i32);
        let mut other = 0;
        while other < 64 {
            let (f, r) = ((other % 8) as i32, (other / 8) as i32);
            if other != square {
                if f == file { table[square][0] |= 1 << other; }
                if r == rank { table[square][1] |= 1 << other; }
                if f - r == file - rank { table[square][2] |= 1 << other; }
                if f + r == file + rank { table[square][3] |= 1 << other; }
            }
            other += 1;
        }
        square += 1;
    }
    table
};

/// Sliding attacks along one line: subtracting the slider from the blockers
/// flips every bit up to the first blocker; mirroring does the other direction.
#[inline(always)]
fn line(square: usize, occupied: u64, mask: u64) -> u64 {
    let blockers = occupied & mask;
    let bit = 1u64 << square;
    let up = blockers.wrapping_sub(bit);
    let down = blockers.reverse_bits().wrapping_sub(bit.reverse_bits()).reverse_bits();
    (up ^ down) & mask
}

#[inline(always)]
pub fn rook(square: usize, occupied: u64) -> u64 {
    line(square, occupied, LINES[square][0]) | line(square, occupied, LINES[square][1])
}

#[inline(always)]
pub fn bishop(square: usize, occupied: u64) -> u64 {
    line(square, occupied, LINES[square][2]) | line(square, occupied, LINES[square][3])
}

#[inline(always)]
pub fn queen(square: usize, occupied: u64) -> u64 {
    rook(square, occupied) | bishop(square, occupied)
}

/// Squares attacked by all pawns of one colour.
#[inline(always)]
pub fn pawns(set: u64, white: bool) -> u64 {
    if white {
        ((set & !FILE_A) << 7) | ((set & !FILE_H) << 9)
    } else {
        ((set & !FILE_A) >> 9) | ((set & !FILE_H) >> 7)
    }
}
