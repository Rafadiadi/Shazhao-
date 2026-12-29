//! Explains moves in Indonesian. Every claim is checked on the board or along
//! the engine's line before it is said.

use crate::{attacks as at, movegen::{bits, legal}, pgn::san, position::*, search::{mate_in, Line}};
use serde::{Deserialize, Serialize};

const VALUE: [i32; 6] = [1, 3, 3, 5, 9, 100];
const NAME: [&str; 6] = ["pion", "kuda", "gajah", "benteng", "menteri", "raja"];

/// Kinds of mistakes, also used to count what a player should practise.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Theme { SkakmatTerlewat, KenaSkakmat, BidakGratis, Garpu, Taktik, UntungTerlewat, Posisi }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Explanation {
    pub theme: Theme,
    pub title: String,
    pub text: String,
    /// What would have been better, and why.
    pub better: String,
    /// Squares worth marking on the board.
    pub squares: Vec<String>,
}

pub fn piece_name(p: &Position, square: usize) -> &'static str { p.piece_at(square).map_or("bidak", |x| NAME[x.1]) }

fn owned(p: &Position, square: usize) -> String { format!("{}mu di {}", piece_name(p, square), square_name(square)) }

/// "kuda ke f3", "gajah makan pion di f7", "rokade pendek"
pub fn describe(p: &Position, m: Move) -> String {
    let piece = (p.board[m.from()] % 6) as usize;
    if piece == KING && m.from().abs_diff(m.to()) == 2 { return if m.to() > m.from() { "rokade pendek" } else { "rokade panjang" }.into(); }
    let mut text = if p.board[m.to()] != NONE { format!("{} makan {} di {}", NAME[piece], piece_name(p, m.to()), square_name(m.to())) }
        else if p.is_capture(m) { format!("pion makan pion di {} (en passant)", square_name(m.to())) }
        else { format!("{} ke {}", NAME[piece], square_name(m.to())) };
    if m.promotion() > 0 { text += &format!(" dan menjadi {}", NAME[m.promotion()]); }
    text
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

fn list(items: &[String]) -> String {
    match items { [] => String::new(), [one] => one.clone(), [head @ .., last] => format!("{} dan {last}", head.join(", ")) }
}

fn worth(points: i32) -> &'static str {
    match points { ..=1 => "satu pion", 2 => "dua pion", 3..=4 => "satu perwira ringan", 5..=6 => "satu benteng", _ => "banyak materi" }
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
pub fn purpose(p: &Position, line: &Line) -> (Theme, String, Vec<usize>) {
    let us = p.side;
    let Some(&m) = line.pv.first() else { return (Theme::Posisi, String::new(), vec![]) };
    let next = p.play(m).unwrap();
    let mv = describe(p, m);
    if let Some(n) = mate_in(line.score).filter(|&n| n > 0) {
        let text = if n == 1 { format!("{mv} langsung skakmat.") } else { format!("{mv} memulai skakmat dalam {n} langkah: {}.", line_text(p, &line.pv, n as usize * 2 - 1)) };
        return (Theme::SkakmatTerlewat, text, vec![m.from(), m.to()]);
    }
    let gain = swing(p, &line.pv, us);
    if gain >= 1 && p.board[m.to()] != NONE && p.see(m) >= 80 {
        let victim = piece_name(p, m.to());
        let defended = next.attacked(m.to(), us ^ 1);
        return (Theme::UntungTerlewat, if defended { format!("{mv}. Setelah saling makan, kamu untung sekitar {}.", worth(gain)) } else { format!("{mv}. {} itu tidak dijaga siapa pun.", capital(victim)) }, vec![m.from(), m.to()]);
    }
    let forked = targets(&next, m.to());
    if gain >= 2 && forked.len() >= 2 {
        let names: Vec<String> = forked.iter().map(|&x| format!("{} di {}", piece_name(&next, x), square_name(x))).collect();
        return (Theme::Garpu, format!("{mv} menyerang {} sekaligus. Lawan hanya bisa menyelamatkan satu.", list(&names)), std::iter::once(m.to()).chain(forked).collect());
    }
    if gain >= 2 { return (Theme::Taktik, format!("{mv} memulai rangkaian yang memenangkan {}: {}.", worth(gain), line_text(p, &line.pv, 5)), vec![m.from(), m.to()]); }
    let piece = (p.board[m.from()] % 6) as usize;
    let occupied = p.occupied();
    // Defence: the moved piece was in danger.
    if in_danger(p, us).contains(&m.from()) { return (Theme::BidakGratis, format!("{mv} menyelamatkan {} dari serangan.", NAME[piece]), vec![m.from(), m.to()]); }
    // While the opponent is in check nothing can be said about what is protected.
    if let Some(&saved) = in_danger(p, us).iter().filter(|_| !next.in_check()).find(|&&x| x != m.from() && !in_danger(&with_side(&next, us), us).contains(&x)) {
        return (Theme::BidakGratis, format!("{mv} melindungi {}.", owned(p, saved)), vec![m.to(), saved]);
    }
    let text = if let [only] = forked[..] { if only == next.king(us ^ 1) { format!("{mv} memberi skak dan memaksa lawan menjawab.") } else { format!("{mv} menyerang {} di {}, jadi lawan harus mengurusnya dulu.", piece_name(&next, only), square_name(only)) } }
        else if piece == KING && m.from().abs_diff(m.to()) == 2 { format!("{mv} mengamankan raja dan membawa benteng ke tengah.") }
        else if next.in_check() { format!("{mv} memberi skak dan memaksa lawan menjawab.") }
        else if (piece == KNIGHT || piece == BISHOP) && m.from() / 8 == us * 7 { format!("{mv} mengeluarkan perwira yang belum bekerja.") }
        else if piece == ROOK && (p.pieces[us][PAWN] & at::FILE_A << (m.to() % 8)) == 0 && m.from() % 8 != m.to() % 8 { format!("{mv} menempatkan benteng di lajur terbuka.") }
        else if piece == PAWN && matches!(m.to() % 8, 3 | 4) && p.fullmove < 15 { format!("{mv} memperebutkan petak tengah.") }
        else if at::pawns(p.pieces[us ^ 1][PAWN], us == BLACK) >> m.from() & 1 == 1 && occupied != 0 { format!("{mv} menghindar dari serangan pion.") }
        else { format!("{mv}. Lanjutannya: {}.", line_text(p, &line.pv, 4)) };
    (Theme::Posisi, text, vec![m.from(), m.to()])
}

pub fn capital(text: &str) -> String { let mut c = text.chars(); c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str()) }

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
    let better = capital(&better);
    let done = |theme, title: &str, text: String, squares: Vec<usize>| Explanation { theme, title: title.into(), text, better: better.clone(), squares: squares.into_iter().map(square_name).collect() };
    if let Some(n) = mate_in(reply.score).filter(|&n| n > 0) {
        let line = line_text(&after, &reply.pv, n as usize * 2 - 1);
        return done(Theme::KenaSkakmat, "Rajamu bisa diskakmat", if n == 1 { format!("Setelah langkah ini lawan langsung skakmat dengan {line}.") } else { format!("Setelah langkah ini lawan punya skakmat dalam {n} langkah: {line}.") }, vec![after.king(us), reply.pv[0].to()]);
    }
    if let Some(n) = mate_in(best.score).filter(|&n| n > 0) {
        return done(Theme::SkakmatTerlewat, "Ada skakmat yang terlewat", if n == 1 { "Kamu bisa skakmat dalam satu langkah di sini.".into() } else { format!("Kamu punya skakmat paksa dalam {n} langkah. Mulailah dengan memeriksa semua skak.") }, marks);
    }
    let start = material(p, us);
    let lost = -(material(&after, us) - start + swing(&after, &reply.pv, us));
    if let Some(&answer) = reply.pv.first().filter(|_| lost >= 1) {
        let target = answer.to();
        let answer_text = describe(&after, answer);
        if after.board[target] != NONE && after.see(answer) >= 80 {
            let victim = owned(&after, target);
            let text = if target == played.to() { format!("{} pindah ke petak yang dijaga lawan. Sekarang {answer_text}, dan kamu rugi {}.", capital(NAME[(p.board[played.from()] % 6) as usize]), worth(lost)) }
                else if in_danger(p, us).contains(&target) { format!("{} sudah terancam sebelum langkah ini, tapi belum kamu selamatkan. Sekarang {answer_text}.", capital(&victim)) }
                else if p.attackers(target, p.occupied()) >> played.from() & 1 == 1 { format!("{} tadi menjaga {victim}. Setelah pindah, {answer_text}.", capital(NAME[(p.board[played.from()] % 6) as usize])) }
                else { format!("Langkah ini membuat {victim} bisa diambil: {answer_text}, dan kamu rugi {}.", worth(lost)) };
            return done(Theme::BidakGratis, "Bidakmu bisa diambil", text, vec![target, answer.from()]);
        }
        if let Some(next) = after.play(answer) {
            let forked = targets(&next, target);
            if lost >= 2 && forked.len() >= 2 {
                let names: Vec<String> = forked.iter().map(|&x| owned(&next, x)).collect();
                return done(Theme::Garpu, "Kena garpu", format!("{} menyerang {} sekaligus. Kamu hanya bisa menyelamatkan satu.", capital(&answer_text), list(&names)), std::iter::once(target).chain(forked).collect());
            }
        }
        if lost >= 2 { return done(Theme::Taktik, "Lawan punya taktik", format!("Lawan bisa memaksa dengan {}, dan pada akhirnya kamu rugi {}.", line_text(&after, &reply.pv, 5), worth(lost)), vec![answer.from(), target]); }
    }
    if missed != Theme::Posisi && missed != Theme::BidakGratis { return done(if missed == Theme::Garpu { Theme::Garpu } else { Theme::UntungTerlewat }, "Ada kesempatan yang terlewat", "Langkahmu tidak langsung merugikan, tapi ada yang jauh lebih kuat di posisi ini.".into(), marks); }
    done(Theme::Posisi, "Posisimu menjadi lebih sulit", format!("Tidak ada bidak yang langsung hilang, tapi lawan mendapat posisi yang lebih enak setelah {}.", line_text(&after, &reply.pv, 3)), marks)
}

/// Three hints, from a question to the move itself.
pub fn hints(p: &Position, best: &Line) -> Vec<String> {
    let Some(&m) = best.pv.first() else { return vec![] };
    let (theme, reason, _) = purpose(p, best);
    let danger = in_danger(p, p.side);
    let first = match theme {
        Theme::SkakmatTerlewat => "Raja lawan bisa diskakmat dari posisi ini. Periksa semua langkah yang memberi skak.".into(),
        Theme::UntungTerlewat => "Ada bidak lawan yang bisa kamu ambil dengan untung. Periksa semua langkah makan.".into(),
        Theme::Garpu => "Cari satu langkah yang menyerang dua bidak sekaligus.".into(),
        Theme::Taktik => "Ada rangkaian yang memenangkan materi. Mulai dari langkah yang memaksa: skak, makan, lalu ancaman.".into(),
        _ if p.in_check() => "Rajamu sedang diskak. Kamu bisa menghindar, menutup, atau memakan penyerangnya.".into(),
        _ if !danger.is_empty() => format!("Awas, {} sedang terancam.", owned(p, danger[0])),
        _ if p.board[m.from()] % 6 == KING as u8 && m.from().abs_diff(m.to()) == 2 => "Apakah rajamu sudah aman?".into(),
        _ if p.fullmove <= 12 => "Belum ada yang mendesak. Bidak mana yang belum ikut bekerja?".into(),
        _ => "Belum ada yang mendesak. Cari bidakmu yang posisinya paling buruk, lalu perbaiki.".into(),
    };
    vec![first, format!("Perhatikan {}.", owned(p, m.from())), capital(&reason)]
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
        println!("{fen}\n  {}: {}\n  {}", e.title, e.text, e.better);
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
        assert!(!e.better.contains("melindungi"), "{e:?}");
        // The rook was the only guard of the knight.
        let e = wrong("3rk3/5ppp/8/8/3N4/8/5PPP/3R2K1 w - - 0 1", "Ra1");
        assert!(e.theme == Theme::BidakGratis && e.text.contains("menjaga kudamu di d4"), "{e:?}");
    }

    #[test]
    fn hints_go_from_question_to_move() {
        let p = Position::from_fen("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        let h = hints(&p, &think(&p));
        assert!(h[0].contains("skak") && h[1].contains("d1") && h[2].contains("skakmat"), "{h:?}");
    }
}
