//! The neural evaluation: 768 piece-square inputs seen from both sides, one
//! hidden layer per side, eight output rows chosen by the number of pieces.
//! Trained by `train` on games the engine played against itself (`selfplay`).

use crate::{movegen::bits, position::*};
use std::sync::OnceLock;

pub const HIDDEN: usize = 256;
pub const BUCKETS: usize = 8;
pub const QA: i32 = 255;
pub const QB: i32 = 64;
pub const SCALE: i32 = 400;

#[repr(C, align(64))]
pub struct Net { inputs: [[i16; HIDDEN]; 768], bias: [i16; HIDDEN], output: [[i16; 2 * HIDDEN]; BUCKETS], output_bias: [i32; BUCKETS] }

static BYTES: &[u8] = include_bytes!("../net.bin");
pub const SIZE: usize = (768 * HIDDEN + HIDDEN + BUCKETS * 2 * HIDDEN) * 2 + BUCKETS * 4;

/// The built-in network, or None when the program was built without one.
pub fn net() -> Option<&'static Net> {
    static NET: OnceLock<Option<Box<Net>>> = OnceLock::new();
    NET.get_or_init(|| parse(BYTES)).as_deref()
}

pub fn parse(bytes: &[u8]) -> Option<Box<Net>> {
    if bytes.len() != SIZE { return None; }
    let mut words = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    // Built on the heap: the network is larger than a comfortable stack frame.
    let mut net: Box<Net> = unsafe { Box::new_zeroed().assume_init() };
    for row in &mut net.inputs { for x in row { *x = words.next()?; } }
    for x in &mut net.bias { *x = words.next()?; }
    for row in &mut net.output { for x in row { *x = words.next()?; } }
    for (x, b) in net.output_bias.iter_mut().zip(bytes[SIZE - BUCKETS * 4..].chunks_exact(4)) { *x = i32::from_le_bytes([b[0], b[1], b[2], b[3]]); }
    Some(net)
}

/// Input number of a piece seen by one side; the board is mirrored so that the
/// own king always stands on the files a to d.
#[inline(always)]
pub fn input(view: usize, king: usize, colour: usize, piece: usize, square: usize) -> usize {
    let turn = if view == BLACK { 56 } else { 0 } ^ if king % 8 > 3 { 7 } else { 0 };
    (colour ^ view) * 384 + piece * 64 + (square ^ turn)
}

#[inline(always)]
pub fn bucket(p: &Position) -> usize { (p.occupied().count_ones() as usize - 1) / 4 }

/// The hidden layer for some position, together with that position.
#[derive(Clone)]
#[repr(C, align(64))]
pub struct Hidden { values: [[i16; HIDDEN]; 2], pieces: [[u64; 6]; 2], mirrored: [bool; 2], fresh: bool }
impl Default for Hidden { fn default() -> Hidden { Hidden { values: [[0; HIDDEN]; 2], pieces: [[0; 6]; 2], mirrored: [false; 2], fresh: true } } }

macro_rules! kernels { ($name:ident $(, $feature:literal)?) => { mod $name {
    use super::*;
    $(#[target_feature(enable = $feature)])?
    pub unsafe fn change(to: &mut [i16; HIDDEN], from: &[i16; HIDDEN], add: &[&[i16; HIDDEN]], take: &[&[i16; HIDDEN]]) {
        match (add, take) {
            ([a], [b]) => for i in 0..HIDDEN { to[i] = from[i].wrapping_add(a[i]).wrapping_sub(b[i]); },
            ([a], [b, c]) => for i in 0..HIDDEN { to[i] = from[i].wrapping_add(a[i]).wrapping_sub(b[i]).wrapping_sub(c[i]); },
            _ => {
                *to = *from;
                for a in add { for i in 0..HIDDEN { to[i] = to[i].wrapping_add(a[i]); } }
                for b in take { for i in 0..HIDDEN { to[i] = to[i].wrapping_sub(b[i]); } }
            }
        }
    }
    $(#[target_feature(enable = $feature)])?
    pub unsafe fn sum(values: &[i16; HIDDEN], weights: &[i16]) -> i32 {
        let weights: &[i16; HIDDEN] = weights.try_into().unwrap();
        let mut total = 0i32;
        for i in 0..HIDDEN {
            let v = values[i].clamp(0, QA as i16);
            // Weights stay below 128, so this product fits in 16 bits.
            total = total.wrapping_add(v.wrapping_mul(weights[i]) as i32 * v as i32);
        }
        total
    }
} } }
kernels!(plain);
#[cfg(target_arch = "x86_64")]
kernels!(wide, "avx2,bmi1,bmi2,popcnt");

#[inline(always)]
fn wide_cpu() -> bool { #[cfg(target_arch = "x86_64")] { std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("bmi2") } #[cfg(not(target_arch = "x86_64"))] { false } }

impl Net {
    /// Centipawns for the side to move. `before` may belong to any position; the
    /// fewer pieces differ, the quicker.
    pub fn evaluate(&self, p: &Position, before: &Hidden, now: &mut Hidden) -> i32 {
        let wide = wide_cpu();
        for view in [WHITE, BLACK] {
            let king = p.king(view);
            let mirrored = king % 8 > 3;
            let empty = [[0u64; 6]; 2];
            let reuse = !before.fresh && before.mirrored[view] == mirrored;
            let (old, from) = if reuse { (&before.pieces, &before.values[view]) } else { (&empty, &self.bias) };
            let (mut add, mut take) = ([&self.bias; 32], [&self.bias; 32]);
            let (mut adds, mut takes) = (0, 0);
            for colour in 0..2 { for piece in 0..6 {
                let (new, old) = (p.pieces[colour][piece], old[colour][piece]);
                if new == old { continue; }
                for square in bits(new & !old) { add[adds] = &self.inputs[input(view, king, colour, piece, square)]; adds += 1; }
                for square in bits(old & !new) { take[takes] = &self.inputs[input(view, king, colour, piece, square)]; takes += 1; }
            } }
            #[cfg(target_arch = "x86_64")]
            if wide { unsafe { wide::change(&mut now.values[view], from, &add[..adds], &take[..takes]); } now.mirrored[view] = mirrored; continue; }
            unsafe { plain::change(&mut now.values[view], from, &add[..adds], &take[..takes]); }
            now.mirrored[view] = mirrored;
        }
        now.pieces = p.pieces;
        now.fresh = false;
        let b = bucket(p);
        let (own, other) = self.output[b].split_at(HIDDEN);
        let (mine, theirs) = (&now.values[p.side], &now.values[p.side ^ 1]);
        #[cfg(target_arch = "x86_64")]
        let total = if wide { unsafe { wide::sum(mine, own) as i64 + wide::sum(theirs, other) as i64 } } else { unsafe { plain::sum(mine, own) as i64 + plain::sum(theirs, other) as i64 } };
        #[cfg(not(target_arch = "x86_64"))]
        let total = unsafe { plain::sum(mine, own) as i64 + plain::sum(theirs, other) as i64 };
        let _ = wide;
        ((total / QA as i64 + self.output_bias[b] as i64) * SCALE as i64 / (QA * QB) as i64).clamp(-20000, 20000) as i32
    }
}

/// One training position, 32 bytes on disk.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Record { pub occupied: u64, pub pieces: [u8; 16], /// for White, in centipawns
    pub score: i16, /// for White: 0 lost, 1 drawn, 2 won
    pub result: u8, pub side: u8, pub spare: [u8; 4] }

impl Record {
    pub fn new(p: &Position, score: i32) -> Record {
        let mut r = Record { occupied: p.occupied(), pieces: [0; 16], score: score.clamp(-10000, 10000) as i16, result: 1, side: p.side as u8, spare: [0; 4] };
        for (i, square) in bits(p.occupied()).enumerate() { r.pieces[i / 2] |= p.board[square] << (i % 2 * 4); }
        r
    }
    pub fn bytes(records: &[Record]) -> &[u8] { unsafe { std::slice::from_raw_parts(records.as_ptr() as *const u8, records.len() * 32) } }
    /// Input numbers for the side to move and for the other side.
    pub fn inputs(&self, out: &mut [[u16; 32]; 2]) -> usize {
        let mut kings = [0; 2];
        let each = |i: usize| (self.pieces[i / 2] >> (i % 2 * 4) & 15) as usize;
        for (i, square) in bits(self.occupied).enumerate() { if each(i) % 6 == KING { kings[each(i) / 6] = square; } }
        let mut n = 0;
        for (i, square) in bits(self.occupied).enumerate() {
            let x = each(i);
            for (k, view) in [self.side as usize, self.side as usize ^ 1].into_iter().enumerate() { out[k][n] = input(view, kings[view], x / 6, x % 6, square) as u16; }
            n += 1;
        }
        n
    }
}
