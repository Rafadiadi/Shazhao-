//! Short algebraic notation and PGN files.

use crate::{movegen::legal, position::*};

pub fn san(p: &Position, m: Move) -> String {
    let piece = (p.board[m.from()] % 6) as usize;
    let mut text = String::new();
    if piece == KING && m.from().abs_diff(m.to()) == 2 {
        text += if m.to() > m.from() { "O-O" } else { "O-O-O" };
    } else {
        let capture = p.is_capture(m);
        let from = square_name(m.from());
        if piece == PAWN {
            if capture { text += &from[..1]; }
        } else {
            text.push(b"PNBRQK"[piece] as char);
            let others: Vec<usize> = legal(p).iter().filter(|o| o.to() == m.to() && o.from() != m.from() && p.board[o.from()] == p.board[m.from()]).map(|o| o.from()).collect();
            if !others.is_empty() {
                if others.iter().all(|o| o % 8 != m.from() % 8) { text += &from[..1]; }
                else if others.iter().all(|o| o / 8 != m.from() / 8) { text += &from[1..]; }
                else { text += &from; }
            }
        }
        if capture { text.push('x'); }
        text += &square_name(m.to());
        if m.promotion() > 0 { text.push('='); text.push(b"PNBRQK"[m.promotion()] as char); }
    }
    if let Some(next) = p.play(m) { if next.in_check() { text.push(if legal(&next).is_empty() { '#' } else { '+' }); } }
    text
}

pub fn parse_san(p: &Position, text: &str) -> Option<Move> {
    let plain: String = text.trim_end_matches(['+', '#', '!', '?']).chars().filter(|c| !matches!(c, 'x' | '=' | '-')).collect();
    let moves = legal(p);
    let castle = |target: usize| moves.iter().copied().find(|m| p.board[m.from()] % 6 == KING as u8 && m.from().abs_diff(m.to()) == 2 && m.to() % 8 == target);
    match plain.as_str() { "OO" | "00" => return castle(6), "OOO" | "000" => return castle(2), _ => {} }
    let mut rest = plain.as_str();
    let mut promotion = 0;
    if let Some(i) = rest.len().checked_sub(1).and_then(|i| rest.is_char_boundary(i).then_some(i)) {
        if let Some(piece) = b"PNBRQ".iter().position(|&c| c as char == rest[i..].chars().next().unwrap_or(' ')) { promotion = piece; rest = &rest[..i]; }
    }
    let piece = match rest.chars().next()? { c @ ('N' | 'B' | 'R' | 'Q' | 'K') => { rest = &rest[1..]; b"PNBRQK".iter().position(|&x| x as char == c)? } _ => PAWN };
    if rest.len() < 2 || !rest.is_ascii() { return None; }
    let (hint, target) = rest.split_at(rest.len() - 2);
    let to = parse_square(target)?;
    let mut fitting = moves.into_iter().filter(|m| {
        let from = square_name(m.from());
        m.to() == to && p.board[m.from()] % 6 == piece as u8 && m.promotion() == promotion && hint.chars().all(|c| from.contains(c))
    });
    let found = fitting.next()?;
    fitting.next().is_none().then_some(found)
}

#[derive(Clone, Debug, Default)]
pub struct Game { pub tags: Vec<(String, String)>, pub start: String, pub moves: Vec<Move>, pub result: String }

impl Game {
    pub fn tag(&self, name: &str) -> Option<&str> { self.tags.iter().find(|t| t.0 == name).map(|t| t.1.as_str()) }
}

/// Reads the first game. Comments, variations and annotation marks are skipped.
pub fn parse(text: &str) -> Result<Game, String> {
    let mut game = Game { start: START.into(), result: "*".into(), ..Default::default() };
    let mut body = String::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.starts_with('[') && line.ends_with(']') {
            if !body.trim().is_empty() { break; }
            let inner = &line[1..line.len() - 1];
            if let Some((name, value)) = inner.split_once(' ') { game.tags.push((name.into(), value.trim().trim_matches('"').into())); }
        } else { body += line.split(';').next().unwrap_or(""); body.push(' '); }
    }
    if let Some(fen) = game.tag("FEN") { game.start = fen.into(); }
    let (mut comment, mut depth, mut clean) = (false, 0, String::new());
    for c in body.chars() {
        match c {
            '{' if !comment => comment = true,
            '}' => { comment = false; clean.push(' '); }
            _ if comment => {}
            '(' => depth += 1,
            ')' => { depth = (depth - 1i32).max(0); clean.push(' '); }
            _ if depth > 0 => {}
            _ => clean.push(c),
        }
    }
    let mut p = Position::from_fen(&game.start)?;
    for word in clean.split_whitespace() {
        if matches!(word, "1-0" | "0-1" | "1/2-1/2" | "*") { game.result = word.into(); break; }
        if word.starts_with('$') { continue; }
        // "12.e4" and "12...e5" come glued together in many files.
        let word = match word.rfind('.') { Some(i) if word[..i].chars().all(|c| c.is_ascii_digit() || c == '.') => &word[i + 1..], _ => word };
        if word.is_empty() || word.chars().all(|c| c.is_ascii_digit()) && word != "00" { continue; }
        let m = parse_san(&p, word).ok_or_else(|| format!("Langkah ke-{} ({word}) tidak bisa dibaca.", game.moves.len() / 2 + 1))?;
        game.moves.push(m);
        p = p.play(m).unwrap();
    }
    if game.moves.is_empty() { return Err("Tidak ada langkah catur di teks ini.".into()); }
    Ok(game)
}

pub fn write(game: &Game) -> String {
    let mut text: String = game.tags.iter().map(|(name, value)| format!("[{name} \"{}\"]\n", value.replace('"', "'"))).collect();
    text.push('\n');
    let mut p = Position::from_fen(&game.start).unwrap_or_else(|_| Position::start());
    let mut width = 0;
    for (i, &m) in game.moves.iter().enumerate() {
        let number = if p.side == WHITE { format!("{}. ", p.fullmove) } else if i == 0 { format!("{}... ", p.fullmove) } else { String::new() };
        let word = format!("{number}{} ", san(&p, m));
        if width + word.len() > 80 { text.push('\n'); width = 0; }
        width += word.len();
        text += &word;
        let Some(next) = p.play(m) else { break };
        p = next;
    }
    text + &game.result + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_web_export() {
        let game = parse("[Event \"Live Chess\"]\n[White \"A\"]\n[Result \"1-0\"]\n\n1. e4 {[%clk 0:09:58]} 1... e5 {[%clk 0:09:57]} 2. Bc4 Nc6 $1 (2... Nf6 3. d3) 3. Qh5?! Nf6?? 4. Qxf7# 1-0\n").unwrap();
        assert_eq!(game.moves.len(), 7);
        assert_eq!((game.result.as_str(), game.tag("White")), ("1-0", Some("A")));
        assert_eq!(parse(&write(&game)).unwrap().moves, game.moves);
        assert!(parse("halo dunia").is_err());
        assert!(parse("1. e4 e5 2. Ke3").is_err());
    }

    #[test]
    fn every_legal_move_survives_its_own_notation() {
        for fen in ["r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", "7k/8/8/1Q3Q2/8/8/8/1Q2K3 w - - 0 1"] {
            let p = Position::from_fen(fen).unwrap();
            for m in legal(&p) { assert_eq!(parse_san(&p, &san(&p, m)), Some(m), "{}", san(&p, m)); }
        }
    }
}
