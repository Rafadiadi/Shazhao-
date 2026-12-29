//! Explains moves. The reasons are data (`Say`); ui/lang turns them into
//! sentences, so a new language needs no change here. Every claim is checked on the board or along
//! the engine's line before it is said.

use crate::{attacks as at, movegen::{bits, legal}, pgn::san, position::*, search::{mate_in, Line}};
use serde::{Deserialize, Serialize};

const VALUE: [i32; 6] = [1, 3, 3, 5, 9, 100];
const LETTER: [&str; 6] = ["p", "n", "b", "r", "q", "k"];

/// A sentence: the key of its text in ui/lang and what fills the gaps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Say {
    Keyed { key: String, args: Vec<Arg> },
    /// Finished text from version 0.1.
    Plain(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arg {
    Text(String),
    Number(i32),
    /// Material in pawns.
    Worth(i32),
    /// A kind of piece.
    Name(String),
    /// A piece and its square.
    Piece(String, String),
    /// The player's own piece and its square.
    Yours(String, String),
    Step { piece: String, to: String, takes: Option<String>, passing: bool, castle: Option<String>, promotes: Option<String> },
    List(Vec<Arg>),
}
use Arg::*;

fn say(key: &str, args: Vec<Arg>) -> Say { Say::Keyed { key: key.into(), args } }

/// Kinds of mistakes, also used to count what a player should practise.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Theme { SkakmatTerlewat, KenaSkakmat, BidakGratis, Garpu, Taktik, UntungTerlewat, Posisi }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Explanation {
    pub theme: Theme,
    pub title: Say,
    pub text: Say,
    /// What would have been better, and why.
    pub better: Say,
    /// Squares worth marking on the board.
    pub squares: Vec<String>,
}

fn letter(p: &Position, square: usize) -> String { p.piece_at(square).map_or("p", |x| LETTER[x.1]).into() }
fn piece(p: &Position, square: usize) -> Arg { Piece(letter(p, square), square_name(square)) }
fn yours(p: &Position, square: usize) -> Arg { Yours(letter(p, square), square_name(square)) }
fn text(words: String) -> Arg { Text(words) }

fn describe(p: &Position, m: Move) -> Arg {
    let castling = p.board[m.from()] % 6 == KING as u8 && m.from().abs_diff(m.to()) == 2;
    Step {
        piece: letter(p, m.from()), to: square_name(m.to()),
        takes: p.is_capture(m).then(|| letter(p, m.to())), passing: p.is_capture(m) && p.board[m.to()] == NONE,
        castle: castling.then(|| if m.to() > m.from() { "short" } else { "long" }.into()),
        promotes: (m.promotion() > 0).then(|| LETTER[m.promotion()].into()),
    }
}

pub fn material(p: &Position, colour: usize) -> i32 {
    (PAWN..KING).map(|x| VALUE[x] * (p.pieces[colour][x].count_ones() as i32 - p.pieces[colour ^ 1][x].count_ones() as i32)).sum()
}

/// Material change for `colour` along a line, read where the exchanges are over.
pub fn swing(p: &Position, line: &[Move], colour: usize) -> i32 {
    let (start, mut now) = (material(p, colour), p.clone());
    let mut settled = 0;
    for (i, &m) in line.iter().take(12).enumerate() {
        // The balance counts once the next move is quiet or the line ends.
        let Some(next) = now.play(m) else { break };
        now = next;
        let more = line.get(i + 1).filter(|_| i < 11);
        if more.is_none_or(|&m| !now.is_capture(m) && m.promotion() == 0) { settled = material(&now, colour) - start; }
    }
    settled
}

/// Valuable enemy pieces attacked by the piece on a square: the king, anything
/// worth more than the attacker, or a piece nobody protects.
fn targets(p: &Position, square: usize) -> Vec<usize> {
    let Some((us, piece)) = p.piece_at(square) else { return vec![] };
    let occupied = p.occupied();
    let attacks = match piece { PAWN => at::pawns(1 << square, us == WHITE), KNIGHT => at::KNIGHT[square], BISHOP => at::bishop(square, occupied), ROOK => at::rook(square, occupied), QUEEN => at::queen(square, occupied), _ => at::KING[square] };
    let them = us ^ 1;
    bits(attacks & p.colours[them]).filter(|&to| {
        let victim = (p.board[to] % 6) as usize;
        victim == KING || victim != PAWN && (VALUE[victim] > VALUE[piece] || p.attackers(to, occupied ^ 1 << square) & p.colours[them] == 0)
    }).collect()
}

fn line_text(p: &Position, line: &[Move], plies: usize) -> String {
    let (mut now, mut words) = (p.clone(), Vec::new());
    for &m in line.iter().take(plies) {
        words.push(san(&now, m));
        match now.play(m) { Some(next) => now = next, None => break }
    }
    words.join(" ")
}

/// What a move achieves, seen from the player who makes it.
pub fn purpose(p: &Position, line: &Line) -> (Theme, Say, Vec<usize>) {
    let us = p.side;
    let Some(&m) = line.pv.first() else { return (Theme::Posisi, Say::Plain(String::new()), vec![]) };
    let next = p.play(m).unwrap();
    let mv = describe(p, m);
    let both = vec![m.from(), m.to()];
    if let Some(n) = mate_in(line.score).filter(|&n| n > 0) {
        let why = if n == 1 { say("why-mate1", vec![mv]) } else { say("why-mate", vec![mv, Number(n), text(line_text(p, &line.pv, n as usize * 2 - 1))]) };
        return (Theme::SkakmatTerlewat, why, both);
    }
    let gain = swing(p, &line.pv, us);
    if gain >= 1 && p.board[m.to()] != NONE && p.see(m) >= 80 {
        let guarded = next.attacked(m.to(), us ^ 1);
        return (Theme::UntungTerlewat, if guarded { say("why-trade", vec![mv, Worth(gain)]) } else { say("why-free", vec![mv, Name(letter(p, m.to()))]) }, both);
    }
    let forked = targets(&next, m.to());
    if gain >= 2 && forked.len() >= 2 {
        let names = forked.iter().map(|&x| piece(&next, x)).collect();
        return (Theme::Garpu, say("why-fork", vec![mv, List(names)]), std::iter::once(m.to()).chain(forked).collect());
    }
    if gain >= 2 { return (Theme::Taktik, say("why-tactic", vec![mv, Worth(gain), text(line_text(p, &line.pv, 5))]), both); }
    let kind = (p.board[m.from()] % 6) as usize;
    // Defence: the moved piece was in danger.
    if in_danger(p, us).contains(&m.from()) { return (Theme::BidakGratis, say("why-escape", vec![mv, Name(LETTER[kind].into())]), both); }
    // While the opponent is in check nothing can be said about what is protected.
    if let Some(&saved) = in_danger(p, us).iter().filter(|_| !next.in_check()).find(|&&x| x != m.from() && !in_danger(&with_side(&next, us), us).contains(&x)) {
        return (Theme::BidakGratis, say("why-protect", vec![mv, yours(p, saved)]), vec![m.to(), saved]);
    }
    let why = if kind == KING && m.from().abs_diff(m.to()) == 2 { say("why-castle", vec![mv]) }
        else if next.in_check() { say("why-check", vec![mv]) }
        else if let [only] = forked[..] { say("why-attack", vec![mv, piece(&next, only)]) }
        else if (kind == KNIGHT || kind == BISHOP) && m.from() / 8 == us * 7 { say("why-develop", vec![mv]) }
        else if kind == ROOK && (p.pieces[us][PAWN] & at::FILE_A << (m.to() % 8)) == 0 && m.from() % 8 != m.to() % 8 { say("why-file", vec![mv]) }
        else if kind == PAWN && matches!(m.to() % 8, 3 | 4) && p.fullmove < 15 { say("why-centre", vec![mv]) }
        else if at::pawns(p.pieces[us ^ 1][PAWN], us == BLACK) >> m.from() & 1 == 1 { say("why-dodge", vec![mv]) }
        else { say("why-line", vec![mv, text(line_text(p, &line.pv, 4))]) };
    (Theme::Posisi, why, both)
}

fn with_side(p: &Position, side: usize) -> Position { if p.side == side { p.clone() } else { p.play_null() } }

/// Pieces of `colour` that the other side could capture with profit right now.
pub fn in_danger(p: &Position, colour: usize) -> Vec<usize> {
    let enemy = with_side(p, colour ^ 1);
    let mut found: Vec<(i32, usize)> = Vec::new();
    // When the enemy king is in check the null position is meaningless.
    if p.side == colour && enemy.attacked(enemy.king(colour), colour ^ 1) { return vec![]; }
    for m in legal(&enemy) {
        if enemy.board[m.to()] == NONE { continue; }
        let gain = enemy.see(m);
        if gain >= 200 && !found.iter().any(|x| x.1 == m.to()) { found.push((gain, m.to())); }
    }
    found.sort_by_key(|x| -x.0);
    found.into_iter().map(|x| x.1).collect()
}

/// Why a move was a mistake. `best` is the line from the position before it,
/// `reply` the opponent's line after it.
pub fn explain(p: &Position, played: Move, best: &Line, reply: &Line) -> Explanation {
    let us = p.side;
    let after = p.play(played).unwrap();
    let (missed, better, marks) = purpose(p, best);
    let done = |theme, title: &str, text: Say, squares: Vec<usize>| Explanation { theme, title: say(title, vec![]), text, better: better.clone(), squares: squares.into_iter().map(square_name).collect() };
    if let Some(n) = mate_in(reply.score).filter(|&n| n > 0) {
        let line = text(line_text(&after, &reply.pv, n as usize * 2 - 1));
        return done(Theme::KenaSkakmat, "slip-mated-title", if n == 1 { say("slip-mated1", vec![line]) } else { say("slip-mated", vec![Number(n), line]) }, vec![after.king(us), reply.pv[0].to()]);
    }
    if let Some(n) = mate_in(best.score).filter(|&n| n > 0) {
        return done(Theme::SkakmatTerlewat, "slip-missed-mate-title", if n == 1 { say("slip-missed-mate1", vec![]) } else { say("slip-missed-mate", vec![Number(n)]) }, marks);
    }
    let start = material(p, us);
    let lost = -(material(&after, us) - start + swing(&after, &reply.pv, us));
    if let Some(&answer) = reply.pv.first().filter(|_| lost >= 1) {
        let target = answer.to();
        let taking = describe(&after, answer);
        let mover = Name(letter(p, played.from()));
        if after.board[target] != NONE && after.see(answer) >= 80 {
            let victim = yours(&after, target);
            let why = if target == played.to() { say("slip-guarded", vec![mover, taking, Worth(lost)]) }
                else if in_danger(p, us).contains(&target) { say("slip-ignored", vec![victim, taking]) }
                else if p.attackers(target, p.occupied()) >> played.from() & 1 == 1 { say("slip-left", vec![mover, victim, taking]) }
                else { say("slip-loose", vec![victim, taking, Worth(lost)]) };
            return done(Theme::BidakGratis, "slip-loose-title", why, vec![target, answer.from()]);
        }
        if let Some(next) = after.play(answer) {
            let forked = targets(&next, target);
            if lost >= 2 && forked.len() >= 2 {
                let names = forked.iter().map(|&x| yours(&next, x)).collect();
                return done(Theme::Garpu, "slip-fork-title", say("slip-fork", vec![taking, List(names)]), std::iter::once(target).chain(forked).collect());
            }
        }
        if lost >= 2 { return done(Theme::Taktik, "slip-tactic-title", say("slip-tactic", vec![text(line_text(&after, &reply.pv, 5)), Worth(lost)]), vec![answer.from(), target]); }
    }
    if missed != Theme::Posisi && missed != Theme::BidakGratis { return done(if missed == Theme::Garpu { Theme::Garpu } else { Theme::UntungTerlewat }, "slip-chance-title", say("slip-chance", vec![]), marks); }
    done(Theme::Posisi, "slip-position-title", say("slip-position", vec![text(line_text(&after, &reply.pv, 3))]), marks)
}

/// Three hints, from a question to the move itself.
pub fn hints(p: &Position, best: &Line) -> Vec<Say> {
    let Some(&m) = best.pv.first() else { return vec![] };
    let (theme, reason, _) = purpose(p, best);
    let danger = in_danger(p, p.side);
    let first = match theme {
        Theme::SkakmatTerlewat => say("hint-mate", vec![]),
        Theme::UntungTerlewat => say("hint-win", vec![]),
        Theme::Garpu => say("hint-fork", vec![]),
        Theme::Taktik => say("hint-tactic", vec![]),
        _ if p.in_check() => say("hint-check", vec![]),
        _ if !danger.is_empty() => say("hint-danger", vec![yours(p, danger[0])]),
        _ if p.board[m.from()] % 6 == KING as u8 && m.from().abs_diff(m.to()) == 2 => say("hint-king", vec![]),
        _ if p.fullmove <= 12 => say("hint-develop", vec![]),
        _ => say("hint-improve", vec![]),
    };
    vec![first, say("hint-piece", vec![yours(p, m.from())]), reason]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pgn::parse_san, search::*};

    fn think(p: &Position) -> Line { Searcher::new(16).search(p, &[], Limits { depth: 10, ..Default::default() }, |_| {}) }
    fn wrong(fen: &str, m: &str) -> Explanation {
        let p = Position::from_fen(fen).unwrap();
        let m = parse_san(&p, m).unwrap();
        let e = explain(&p, m, &think(&p), &think(&p.play(m).unwrap()));
        
        e
    }

    #[test]
    fn names_the_reason() {
        // Queen moves onto a protected square.
        assert_eq!(wrong("rnbqkbnr/ppp1pppp/3p4/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2", "Qg4").theme, Theme::BidakGratis);
        // Scholar's mate is allowed.
        assert_eq!(wrong("r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3", "Nf6").theme, Theme::KenaSkakmat);
        // Mate in one is not played.
        assert_eq!(wrong("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", "Rd2").theme, Theme::SkakmatTerlewat);
        // A knight fork of king and rook.
        assert_eq!(wrong("r3k3/ppp2ppp/8/8/1n6/8/PP1P1PPP/R3K2R w KQq - 0 1", "h3").theme, Theme::Garpu);
        // A check is called a check, not a defence of the knight.
        let e = wrong("r1b1kbnr/pppp1ppp/8/4N1q1/2BnP3/8/PPPP1PPP/RNBQK2R w KQkq - 1 5", "Nxf7");
        assert!(matches!(&e.better, Say::Keyed { key, .. } if key == "why-check"), "{e:?}");
        // The rook was the only guard of the knight.
        let e = wrong("3rk3/5ppp/8/8/3N4/8/5PPP/3R2K1 w - - 0 1", "Ra1");
        assert!(e.theme == Theme::BidakGratis && e.text == say("slip-left", vec![Name("r".into()), Yours("n".into(), "d4".into()), Step { piece: "r".into(), to: "d4".into(), takes: Some("n".into()), passing: false, castle: None, promotes: None }]), "{e:?}");
    }

    #[test]
    fn hints_go_from_question_to_move() {
        let p = Position::from_fen("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        let h = hints(&p, &think(&p));
        assert!(h[0] == say("hint-mate", vec![]) && h[1] == say("hint-piece", vec![Yours("r".into(), "d1".into())]) && matches!(&h[2], Say::Keyed { key, .. } if key == "why-mate1"), "{h:?}");
    }
}
