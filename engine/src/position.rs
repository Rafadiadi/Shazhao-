//! A chess position: pieces, side to move, castling rights and en passant.

use crate::attacks as at;
use std::fmt;

pub const PAWN: usize = 0;
pub const KNIGHT: usize = 1;
pub const BISHOP: usize = 2;
pub const ROOK: usize = 3;
pub const QUEEN: usize = 4;
pub const KING: usize = 5;
pub const NONE: u8 = 12;
pub const WHITE: usize = 0;
pub const BLACK: usize = 1;

pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const LETTERS: &[u8; 12] = b"PNBRQKpnbrqk";

/// from | to << 6 | promotion piece << 12 (0: none)
#[derive(Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Move(pub u16);

impl Move {
    pub const NULL: Move = Move(0);
    #[inline(always)]
    pub fn new(from: usize, to: usize, promotion: usize) -> Move { Move((from | to << 6 | promotion << 12) as u16) }
    #[inline(always)]
    pub fn from(self) -> usize { (self.0 & 63) as usize }
    #[inline(always)]
    pub fn to(self) -> usize { (self.0 >> 6 & 63) as usize }
    #[inline(always)]
    pub fn promotion(self) -> usize { (self.0 >> 12) as usize }
}

pub fn square_name(square: usize) -> String {
    format!("{}{}", (b'a' + (square % 8) as u8) as char, square / 8 + 1)
}

pub fn parse_square(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    (b.len() == 2 && (b'a'..=b'h').contains(&b[0]) && (b'1'..=b'8').contains(&b[1])).then(|| (b[1] - b'1') as usize * 8 + (b[0] - b'a') as usize)
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", square_name(self.from()), square_name(self.to()))?;
        if self.promotion() > 0 { write!(f, "{}", b"pnbrq"[self.promotion()] as char)?; }
        Ok(())
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Display::fmt(self, f) }
}

const fn random(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

static KEYS: [[u64; 64]; 13] = {
    let (mut table, mut i) = ([[0; 64]; 13], 0);
    while i < 13 * 64 {
        table[i / 64][i % 64] = random(i as u64 * 0x1357_9bdf + 7);
        i += 1;
    }
    table
};
pub const SIDE_KEY: u64 = random(0xdead_beef);

/// Castling rights that survive a move from or to a square.
static RIGHTS: [u8; 64] = {
    let mut table = [15u8; 64];
    table[4] = 12; table[7] = 14; table[0] = 13;
    table[60] = 3; table[63] = 11; table[56] = 7;
    table
};

#[derive(Clone)]
pub struct Position {
    pub pieces: [[u64; 6]; 2],
    pub colours: [u64; 2],
    pub board: [u8; 64],
    pub side: usize,
    /// 1 K, 2 Q, 4 k, 8 q
    pub castling: u8,
    pub en_passant: u8,
    pub halfmove: u16,
    pub fullmove: u16,
    pub key: u64,
}

impl Position {
    pub fn start() -> Position { Position::from_fen(START).unwrap() }

    pub fn from_fen(fen: &str) -> Result<Position, String> {
        let mut parts = fen.split_whitespace();
        let mut p = Position { pieces: [[0; 6]; 2], colours: [0; 2], board: [NONE; 64], side: WHITE, castling: 0, en_passant: 64, halfmove: 0, fullmove: 1, key: 0 };
        let rows: Vec<&str> = parts.next().ok_or("FEN kosong")?.split('/').collect();
        if rows.len() != 8 { return Err("FEN harus punya 8 baris".into()); }
        for (row, text) in rows.iter().enumerate() {
            let mut file = 0;
            for c in text.bytes() {
                if (b'1'..=b'8').contains(&c) { file += (c - b'0') as usize; continue; }
                let piece = LETTERS.iter().position(|&x| x == c).ok_or("Huruf bidak di FEN tidak dikenal")?;
                if file > 7 { return Err("Baris FEN terlalu panjang".into()); }
                p.put(piece / 6, piece % 6, (7 - row) * 8 + file);
                file += 1;
            }
            if file != 8 { return Err("Baris FEN tidak lengkap".into()); }
        }
        p.side = match parts.next().unwrap_or("w") { "w" => WHITE, "b" => BLACK, _ => return Err("Giliran di FEN salah".into()) };
        for c in parts.next().unwrap_or("-").bytes() {
            // A right without its king and rook at home is ignored.
            let (bit, king, rook, colour) = match c { b'K' => (1, 4, 7, 0), b'Q' => (2, 4, 0, 0), b'k' => (4, 60, 63, 1), b'q' => (8, 60, 56, 1), _ => continue };
            if p.board[king] == (colour * 6 + KING) as u8 && p.board[rook] == (colour * 6 + ROOK) as u8 { p.castling |= bit; }
        }
        if let Some(square) = parse_square(parts.next().unwrap_or("-")) { p.set_en_passant(square); }
        p.halfmove = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        p.fullmove = parts.next().and_then(|x| x.parse().ok()).unwrap_or(1).max(1);
        if p.pieces[0][KING].count_ones() != 1 || p.pieces[1][KING].count_ones() != 1 { return Err("Setiap pihak harus punya satu raja".into()); }
        if (p.pieces[0][PAWN] | p.pieces[1][PAWN]) & (at::RANK_1 | at::RANK_1 << 56) != 0 { return Err("Pion tidak boleh ada di baris 1 atau 8".into()); }
        if p.attacked(p.king(p.side ^ 1), p.side) { return Err("Raja yang tidak melangkah sedang diskak".into()); }
        p.key = p.compute_key();
        Ok(p)
    }

    pub fn fen(&self) -> String {
        let mut text = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let piece = self.board[rank * 8 + file];
                if piece == NONE { empty += 1; continue; }
                if empty > 0 { text += &empty.to_string(); empty = 0; }
                text.push(LETTERS[piece as usize] as char);
            }
            if empty > 0 { text += &empty.to_string(); }
            if rank > 0 { text.push('/'); }
        }
        let rights: String = "KQkq".chars().enumerate().filter(|(i, _)| self.castling >> i & 1 == 1).map(|x| x.1).collect();
        format!("{text} {} {} {} {} {}", if self.side == WHITE { 'w' } else { 'b' }, if rights.is_empty() { "-" } else { &rights },
            if self.en_passant < 64 { square_name(self.en_passant as usize) } else { "-".into() }, self.halfmove, self.fullmove)
    }

    pub fn compute_key(&self) -> u64 {
        let mut key = 0;
        for (square, &piece) in self.board.iter().enumerate() { if piece != NONE { key ^= KEYS[piece as usize][square]; } }
        key ^= KEYS[12][self.castling as usize];
        if self.en_passant < 64 { key ^= KEYS[12][16 + (self.en_passant % 8) as usize]; }
        if self.side == BLACK { key ^= SIDE_KEY; }
        key
    }

    /// Kept only when a pawn can actually capture, so equal positions get equal keys.
    fn set_en_passant(&mut self, square: usize) {
        let near = at::pawns(1 << square, self.side == BLACK);
        self.en_passant = if near & self.pieces[self.side][PAWN] != 0 { square as u8 } else { 64 };
    }

    #[inline(always)]
    fn put(&mut self, colour: usize, piece: usize, square: usize) {
        self.pieces[colour][piece] |= 1 << square;
        self.colours[colour] |= 1 << square;
        self.board[square] = (colour * 6 + piece) as u8;
        self.key ^= KEYS[colour * 6 + piece][square];
    }

    #[inline(always)]
    fn take(&mut self, colour: usize, piece: usize, square: usize) {
        self.pieces[colour][piece] &= !(1 << square);
        self.colours[colour] &= !(1 << square);
        self.board[square] = NONE;
        self.key ^= KEYS[colour * 6 + piece][square];
    }

    #[inline(always)]
    pub fn occupied(&self) -> u64 { self.colours[0] | self.colours[1] }
    #[inline(always)]
    pub fn king(&self, colour: usize) -> usize { self.pieces[colour][KING].trailing_zeros() as usize }
    #[inline(always)]
    pub fn piece_at(&self, square: usize) -> Option<(usize, usize)> {
        let piece = self.board[square] as usize;
        (piece < 12).then_some((piece / 6, piece % 6))
    }

    /// Every piece of both colours that attacks a square.
    #[inline(always)]
    pub fn attackers(&self, square: usize, occupied: u64) -> u64 {
        let (w, b) = (&self.pieces[0], &self.pieces[1]);
        at::pawns(1 << square, false) & w[PAWN] | at::pawns(1 << square, true) & b[PAWN]
            | at::KNIGHT[square] & (w[KNIGHT] | b[KNIGHT])
            | at::KING[square] & (w[KING] | b[KING])
            | at::rook(square, occupied) & (w[ROOK] | b[ROOK] | w[QUEEN] | b[QUEEN])
            | at::bishop(square, occupied) & (w[BISHOP] | b[BISHOP] | w[QUEEN] | b[QUEEN])
    }

    #[inline(always)]
    pub fn attacked(&self, square: usize, by: usize) -> bool { self.attackers(square, self.occupied()) & self.colours[by] != 0 }
    #[inline(always)]
    pub fn in_check(&self) -> bool { self.attacked(self.king(self.side), self.side ^ 1) }

    #[inline(always)]
    pub fn is_capture(&self, m: Move) -> bool {
        self.board[m.to()] != NONE || (m.to() == self.en_passant as usize && self.board[m.from()] % 6 == PAWN as u8)
    }

    /// The position after a pseudo-legal move; None when it leaves the king in check.
    #[inline(always)]
    pub fn play(&self, m: Move) -> Option<Position> {
        let mut p = self.clone();
        let (us, them, from, to) = (self.side, self.side ^ 1, m.from(), m.to());
        let piece = (self.board[from] % 6) as usize;
        if p.en_passant < 64 { p.key ^= KEYS[12][16 + (p.en_passant % 8) as usize]; }
        p.halfmove += 1;
        if let Some((colour, victim)) = self.piece_at(to) { p.take(colour, victim, to); p.halfmove = 0; }
        p.take(us, piece, from);
        p.put(us, if m.promotion() > 0 { m.promotion() } else { piece }, to);
        let passed = self.en_passant as usize;
        p.en_passant = 64;
        if piece == PAWN {
            p.halfmove = 0;
            if to == passed { p.take(them, PAWN, to ^ 8); }
        } else if piece == KING && from.abs_diff(to) == 2 {
            let (rook, target) = if to > from { (to + 1, to - 1) } else { (to - 2, to + 1) };
            p.take(us, ROOK, rook);
            p.put(us, ROOK, target);
        }
        let rights = p.castling & RIGHTS[from] & RIGHTS[to];
        if rights != p.castling { p.key ^= KEYS[12][p.castling as usize] ^ KEYS[12][rights as usize]; p.castling = rights; }
        if p.attacked(p.king(us), them) { return None; }
        p.side = them;
        p.key ^= SIDE_KEY;
        if piece == PAWN && from.abs_diff(to) == 16 {
            p.set_en_passant((from + to) / 2);
            if p.en_passant < 64 { p.key ^= KEYS[12][16 + (p.en_passant % 8) as usize]; }
        }
        if us == BLACK { p.fullmove += 1; }
        Some(p)
    }

    pub fn play_null(&self) -> Position {
        let mut p = self.clone();
        if p.en_passant < 64 { p.key ^= KEYS[12][16 + (p.en_passant % 8) as usize]; p.en_passant = 64; }
        p.side ^= 1;
        p.key ^= SIDE_KEY;
        p.halfmove += 1;
        p
    }

    /// Neither side can ever give mate: bare kings, or one minor piece in total.
    pub fn dead(&self) -> bool {
        let heavy = |c: usize| self.pieces[c][PAWN] | self.pieces[c][ROOK] | self.pieces[c][QUEEN];
        if heavy(0) | heavy(1) != 0 { return false; }
        let knights = self.pieces[0][KNIGHT] | self.pieces[1][KNIGHT];
        let bishops = self.pieces[0][BISHOP] | self.pieces[1][BISHOP];
        const DARK: u64 = 0xaa55_aa55_aa55_aa55;
        (knights | bishops).count_ones() <= 1 || knights == 0 && (bishops & DARK == 0 || bishops & !DARK == 0)
    }

    /// Material the side to move wins by capturing on a square, with best play
    /// of both sides on that square (static exchange evaluation).
    pub fn see(&self, m: Move) -> i32 {
        const VALUE: [i32; 6] = [100, 320, 330, 500, 900, 20000];
        let (from, to) = (m.from(), m.to());
        let mut gain = [0i32; 32];
        let mut occupied = self.occupied();
        gain[0] = if self.board[to] != NONE { VALUE[(self.board[to] % 6) as usize] } else { 0 };
        let mut on_square = VALUE[(self.board[from] % 6) as usize];
        if self.board[from] % 6 == PAWN as u8 && to == self.en_passant as usize { gain[0] = 100; occupied ^= 1 << (to ^ 8); }
        if m.promotion() > 0 { gain[0] += VALUE[m.promotion()] - 100; on_square = VALUE[m.promotion()]; }
        occupied ^= 1 << from;
        let (mut side, mut depth) = (self.side ^ 1, 0);
        loop {
            let attackers = self.attackers(to, occupied) & occupied;
            let own = attackers & self.colours[side];
            if own == 0 || depth == 30 { break; }
            let piece = (0..6).find(|&p| own & self.pieces[side][p] != 0).unwrap();
            // The king may not capture a protected piece.
            if piece == KING && attackers & self.colours[side ^ 1] != 0 { break; }
            depth += 1;
            gain[depth] = on_square - gain[depth - 1];
            on_square = VALUE[piece];
            let set = own & self.pieces[side][piece];
            occupied ^= set & set.wrapping_neg();
            side ^= 1;
        }
        while depth > 0 { gain[depth - 1] = -(-gain[depth - 1]).max(gain[depth]); depth -= 1; }
        gain[0]
    }
}
