//! Everything behind the window: one `call` per action of the page, and one
//! JSON file with the player's data.

mod clock;
mod store;

use clock::Clock;

use serde::Deserialize;
use serde_json::{json, Value};
use shazhao_engine::{coach::{self, Theme}, movegen::legal, pgn, play::{self, LEVELS}, position::*, review, search::*};
use std::{path::PathBuf, sync::{Mutex, OnceLock}, time::Duration};
pub use store::*;

/// How much the review thinks about each position.
const REVIEW_NODES: u64 = 400_000;
/// Days until a mistake comes back, after each correct answer in a row.
const INTERVALS: [i64; 5] = [1, 3, 7, 16, 35];

pub struct Core { store: Mutex<Store>, engine: Mutex<Option<Searcher>>, documents: PathBuf }

struct Puzzle { id: String, fen: String, moves: Vec<String>, rating: i32, theme: String }

fn puzzles() -> &'static [Puzzle] {
    static ALL: OnceLock<Vec<Puzzle>> = OnceLock::new();
    ALL.get_or_init(|| {
        let rows: Vec<(String, String, String, i32, String)> = serde_json::from_str(include_str!("../data/puzzles.json")).unwrap();
        rows.into_iter().map(|(id, fen, moves, rating, theme)| Puzzle { id, fen, moves: moves.split(' ').map(String::from).collect(), rating, theme }).collect()
    })
}

/// The puzzles that train what a mistake was about.
fn related(theme: Theme) -> &'static [&'static str] {
    match theme {
        Theme::SkakmatTerlewat => &["mateIn1", "mateIn2", "mateIn3", "backRankMate"],
        Theme::KenaSkakmat => &["mateIn1", "backRankMate", "defensiveMove"],
        Theme::BidakGratis | Theme::UntungTerlewat => &["hangingPiece", "trappedPiece"],
        Theme::Garpu => &["fork"],
        Theme::Taktik => &["pin", "skewer", "discoveredAttack", "deflection", "attraction"],
        Theme::Posisi => &["endgame", "promotion", "defensiveMove"],
    }
}

fn find(p: &Position, text: &str) -> Result<Move, String> { legal(p).into_iter().find(|m| m.to_string() == text).ok_or_else(|| "error-illegal".into()) }

struct Played { positions: Vec<Position>, moves: Vec<Move> }

fn follow(start: &str, moves: &[String]) -> Result<Played, String> {
    let mut played = Played { positions: vec![if start.is_empty() { Position::start() } else { Position::from_fen(start)? }], moves: vec![] };
    for text in moves {
        let p = played.positions.last().unwrap();
        let m = find(p, text)?;
        let next = p.play(m).unwrap();
        played.moves.push(m);
        played.positions.push(next);
    }
    Ok(played)
}

impl Played {
    fn last(&self) -> &Position { self.positions.last().unwrap() }
    fn earlier(&self) -> Vec<u64> { self.positions[..self.positions.len() - 1].iter().map(|p| p.key).collect() }
    fn sans(&self) -> Vec<String> { self.moves.iter().zip(&self.positions).map(|(&m, p)| pgn::san(p, m)).collect() }
    /// Result and reason when the game is over.
    fn over(&self) -> Option<(&'static str, &'static str)> {
        let p = self.last();
        if legal(p).is_empty() { return Some(if !p.in_check() { ("1/2-1/2", "over-stalemate") } else if p.side == WHITE { ("0-1", "over-mate") } else { ("1-0", "over-mate") }); }
        if p.dead() { return Some(("1/2-1/2", "over-dead")); }
        if p.halfmove >= 100 { return Some(("1/2-1/2", "over-fifty")); }
        if self.positions.iter().filter(|x| x.key == p.key).count() >= 3 { return Some(("1/2-1/2", "over-repeat")); }
        None
    }
}

fn board(p: &Position) -> Value {
    json!({
        "fen": p.fen(), "turn": p.side,
        "check": p.in_check().then(|| square_name(p.king(p.side))),
        "legal": legal(p).iter().map(|m| m.to_string()).collect::<Vec<_>>(),
    })
}

/// Engine work needs more stack than a window thread has.
fn deep<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| std::thread::Builder::new().stack_size(16 << 20).spawn_scoped(scope, work).unwrap().join().unwrap())
}

fn seed() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.as_nanos() as u64) }

#[derive(Deserialize, Default)]
#[serde(default)]
struct Args {
    /// Days since 1970 in the player's time zone.
    today: i64,
    date: String,
    start: String,
    moves: Vec<String>,
    level: usize,
    side: usize,
    id: String,
    answer: String,
    step: usize,
    pgn: String,
    /// Names in the player's language.
    player: String,
    rival: String,
    resigned: bool,
    /// The side to move ran out of time.
    flagged: bool,
    tempo: String,
    spent: Vec<u32>,
    used: u32,
    failed: bool,
    theme: String,
    settings: Option<Settings>,
}

impl Core {
    pub fn new(data: PathBuf, documents: PathBuf) -> Core { Core { store: Mutex::new(Store::open(data)), engine: Mutex::new(None), documents } }

    pub fn call(&self, name: &str, args: Value, progress: &(dyn Fn(f64) + Sync)) -> Result<Value, String> {
        let a: Args = serde_json::from_value(args).map_err(|e| e.to_string())?;
        match name {
            "home" => Ok(self.home(&a)),
            "levels" => Ok(self.levels()),
            "position" => {
                let played = follow(&a.start, &a.moves)?;
                let mut out = board(played.last());
                out["sans"] = json!(played.sans());
                out["over"] = json!(played.over().map(|(result, reason)| json!({ "result": result, "reason": reason })));
                Ok(out)
            }
            "reply" => {
                let played = follow(&a.start, &a.moves)?;
                let pace = Clock::parse(&a.tempo).map(|clock| clock.pace(&a.spent, play::Random(seed()).next()));
                let m = self.think(|engine| play::choose(engine, played.last(), &played.earlier(), a.level, seed(), pace.map(Duration::from_millis)));
                Ok(json!({ "move": m.map(|m| m.to_string()), "pace": pace.unwrap_or(450) }))
            }
            "hint" => {
                let played = follow(&a.start, &a.moves)?;
                let line = self.think(|engine| engine.search(played.last(), &played.earlier(), Limits { time: Some(Duration::from_millis(1200)), ..Default::default() }, |_| {}));
                let squares: Vec<String> = line.pv.first().map(|m| vec![square_name(m.from()), square_name(m.to())]).unwrap_or_default();
                Ok(json!({ "hints": coach::hints(played.last(), &line), "squares": squares }))
            }
            "keep" => {
                // The game in progress survives closing the app.
                let mut store = self.store.lock().unwrap();
                store.data.current = (a.level > 0).then(|| Current { level: a.level, side: a.side, moves: a.moves.clone(), tempo: a.tempo.clone(), spent: a.spent.clone(), used: a.used });
                store.save()?;
                Ok(Value::Null)
            }
            "finish" => self.finish(&a),
            "import" => self.import(&a),
            "games" => Ok(json!(self.store.lock().unwrap().data.games.iter().rev().map(|g| json!({
                "id": g.id, "date": g.date, "white": g.white, "black": g.black, "result": g.result, "side": g.side, "moves": g.moves.len(), "tempo": g.tempo,
                "accuracy": g.review.as_ref().and_then(|r| r.accuracy[g.side]), "reviewed": g.review.is_some(),
            })).collect::<Vec<_>>())),
            "review" => self.review(&a, progress),
            "delete_game" => {
                let mut store = self.store.lock().unwrap();
                store.data.games.retain(|g| g.id != a.id);
                store.data.cards.retain(|c| c.game != a.id);
                store.save()?;
                Ok(Value::Null)
            }
            "try" => {
                // An attempt inside a review; nothing is recorded.
                let p = Position::from_fen(&a.start)?;
                let m = find(&p, &a.answer)?;
                let verdict = deep(|| review::judge(&p, m, REVIEW_NODES));
                Ok(json!({ "verdict": verdict, "after": board(&p.play(m).unwrap()) }))
            }
            "card" => Ok(self.card(&a)),
            "answer_card" => self.answer_card(&a),
            "puzzle" => self.puzzle(&a),
            "answer_puzzle" => self.answer_puzzle(&a),
            "progress" => Ok(self.progress(&a)),
            "settings" => {
                let mut store = self.store.lock().unwrap();
                if let Some(mut settings) = a.settings {
                    settings.name = settings.name.trim().chars().take(40).collect();
                    store.data.settings = settings;
                    store.save()?;
                }
                Ok(json!(store.data.settings))
            }
            "erase" => {
                let mut store = self.store.lock().unwrap();
                store.data = Data { settings: store.data.settings.clone(), ..Default::default() };
                store.save()?;
                Ok(Value::Null)
            }
            _ => Err(format!("unknown command {name}")),
        }
    }

    /// The chosen language, empty to follow the system.
    pub fn language(&self) -> String { self.store.lock().unwrap().data.settings.language.clone() }

    pub fn games_folder(&self) -> PathBuf { self.documents.join("Shazhao") }

    fn think<T: Send>(&self, work: impl FnOnce(&mut Searcher) -> T + Send) -> T {
        let mut slot = self.engine.lock().unwrap();
        let engine = slot.get_or_insert_with(|| { let mut engine = Searcher::new(64); engine.threads(review::workers()); engine });
        deep(|| work(engine))
    }

    fn levels(&self) -> Value {
        let store = self.store.lock().unwrap();
        let won = |g: &&Game| g.result == ["1-0", "0-1"][g.side];
        let rows: Vec<Value> = LEVELS.iter().enumerate().map(|(i, level)| {
            let games: Vec<&Game> = store.data.games.iter().filter(|g| g.level == i + 1).collect();
            json!({ "rating": level.rating, "played": games.len(), "won": games.iter().copied().filter(|g| won(&g)).count() })
        }).collect();
        // Two wins in the last three games: time for the next one.
        let mut advice = 1;
        for level in 1..LEVELS.len() {
            let last: Vec<&Game> = store.data.games.iter().rev().filter(|g| g.level == level).take(3).collect();
            if last.iter().copied().filter(|g| won(&g)).count() >= 2 { advice = level + 1; }
        }
        let tempo = store.data.games.iter().rev().find(|g| g.level > 0).map(|g| &g.tempo);
        json!({ "levels": rows, "advice": advice, "tempo": tempo })
    }

    fn home(&self, a: &Args) -> Value {
        let store = self.store.lock().unwrap();
        let d = &store.data;
        let due: Vec<&Card> = d.cards.iter().filter(|c| c.due <= a.today).collect();
        let solved = d.attempts.iter().filter(|t| t.day == a.today).count();
        let unread = d.games.iter().rev().find(|g| g.review.is_none());
        let (kind, fen, side) = if let Some(c) = &d.current {
            let p = follow("", &c.moves).map(|x| x.last().clone()).unwrap_or_else(|_| Position::start());
            ("continue", p.fen(), c.side)
        } else if let Some(g) = unread { ("review", follow(&g.start, &g.moves).map(|x| x.last().fen()).unwrap_or_default(), g.side) }
        else if let Some(c) = due.first() { ("cards", c.fen.clone(), usize::from(c.fen.contains(" b "))) }
        else if !d.games.is_empty() && solved < 10 { ("puzzles", String::new(), 0) }
        else { ("play", String::new(), 0) };
        json!({
            "next": kind, "fen": if fen.is_empty() { START.to_string() } else { fen }, "side": side, "game": unread.map(|g| &g.id),
            "level": d.current.as_ref().map(|c| c.level), "current": d.current,
            "due": due.len(), "waiting": d.cards.len() - due.len(), "tomorrow": d.cards.iter().filter(|c| c.due == a.today + 1).count(),
            "solvedToday": solved, "playedToday": d.games.iter().filter(|g| g.day == a.today).count(), "games": d.games.len(), "name": d.settings.name,
        })
    }

    fn finish(&self, a: &Args) -> Result<Value, String> {
        let played = follow("", &a.moves)?;
        let clock = Clock::parse(&a.tempo);
        let (result, reason) = match played.over() {
            Some(end) => end,
            None if a.flagged && clock.is_some() => {
                let (p, late) = (played.last(), played.last().side);
                // A bare king cannot win, whatever the clock says.
                if p.colours[1 - late].count_ones() == 1 { ("1/2-1/2", "over-time-draw") } else { (["0-1", "1-0"][late], "over-time") }
            }
            None if a.resigned => ([ "0-1", "1-0" ][a.side.min(1)], "over-resign"),
            None => return Err("error-unfinished".into()),
        };
        let mut store = self.store.lock().unwrap();
        let player = if store.data.settings.name.is_empty() { a.player.clone() } else { store.data.settings.name.clone() };
        let rival = a.rival.clone();
        let (white, black) = if a.side == WHITE { (player, rival) } else { (rival, player) };
        let id = store.new_id();
        let game = Game { id: id.clone(), date: a.date.clone(), day: a.today, white, black, side: a.side.min(1), level: a.level, start: String::new(), moves: a.moves.clone(), result: result.into(), review: None, tempo: a.tempo.clone(), spent: a.spent.clone() };
        // A copy as an ordinary file, where other chess programs can open it.
        let tempo = clock.map_or("-".into(), Clock::tag);
        let file = pgn::Game { tags: [("Event", "Shazhao"), ("Date", &a.date.replace('-', ".")), ("White", &game.white), ("Black", &game.black), ("Result", result), ("TimeControl", &tempo)].map(|(k, v)| (k.to_string(), v.to_string())).to_vec(), start: START.into(), moves: played.moves, result: result.into() };
        let kept = store.data.settings.save_games && std::fs::create_dir_all(self.games_folder()).and_then(|_| std::fs::write(self.games_folder().join(format!("{}-{id}.pgn", a.date.replace(|c: char| !c.is_ascii_digit() && c != '-', ""))), pgn::write(&file))).is_ok();
        store.data.games.push(game);
        store.data.current = None;
        store.save()?;
        Ok(json!({ "id": id, "result": result, "reason": reason, "saved": kept }))
    }

    fn import(&self, a: &Args) -> Result<Value, String> {
        if a.pgn.len() > 2_000_000 { return Err("error-big".into()); }
        let game = pgn::parse(&a.pgn)?;
        let mut store = self.store.lock().unwrap();
        let tag = |name: &str, other: &str| game.tag(name).filter(|x| !x.is_empty() && *x != "?").unwrap_or(other).to_string();
        let (white, black) = (tag("White", "White"), tag("Black", "Black"));
        // Without a choice, the player's own name decides.
        let side = if a.side <= 1 { a.side } else if !store.data.settings.name.is_empty() && black.eq_ignore_ascii_case(&store.data.settings.name) { 1 } else { 0 };
        let id = store.new_id();
        store.data.games.push(Game { id: id.clone(), date: tag("Date", &a.date).replace('.', "-"), day: a.today, white, black, side, level: 0, start: if game.start == START { String::new() } else { game.start.clone() }, moves: game.moves.iter().map(|m| m.to_string()).collect(), result: game.result.clone(), review: None, tempo: String::new(), spent: vec![] });
        store.save()?;
        Ok(json!({ "id": id }))
    }

    fn review(&self, a: &Args, progress: &(dyn Fn(f64) + Sync)) -> Result<Value, String> {
        let game = self.store.lock().unwrap().data.games.iter().find(|g| g.id == a.id).cloned().ok_or("error-no-game")?;
        let played = follow(&game.start, &game.moves)?;
        let result = match game.review.clone() {
            Some(done) => done,
            None => {
                let fresh = deep(|| review::review(&played.positions[0], &played.moves, Some(game.side), Clock::parse(&game.tempo).is_some_and(Clock::bullet), REVIEW_NODES, progress));
                let mut store = self.store.lock().unwrap();
                for m in &fresh.moments {
                    if store.data.cards.iter().any(|c| c.fen == m.fen) { continue; }
                    let id = store.new_id();
                    store.data.cards.push(Card { id, game: game.id.clone(), fen: m.fen.clone(), played: m.played_san.clone(), why: m.why.clone(), due: a.today + 1, step: 0, rival: if game.side == WHITE { game.black.clone() } else { game.white.clone() }, date: game.date.clone() });
                }
                if let Some(g) = store.data.games.iter_mut().find(|g| g.id == a.id) { g.review = Some(fresh.clone()); }
                store.save()?;
                fresh
            }
        };
        Ok(json!({ "game": Game { review: None, ..game }, "sans": played.sans(), "fens": played.positions.iter().map(|p| p.fen()).collect::<Vec<_>>(), "review": result }))
    }

    fn card(&self, a: &Args) -> Value {
        let store = self.store.lock().unwrap();
        let due: Vec<&Card> = store.data.cards.iter().filter(|c| c.due <= a.today).collect();
        let next = store.data.cards.iter().map(|c| c.due).filter(|&d| d > a.today).min();
        json!({ "left": due.len(), "total": store.data.cards.len(), "nextIn": next.map(|d| d - a.today), "card": due.iter().min_by_key(|c| (c.due, c.step)).map(|c| {
            json!({ "id": c.id, "fen": c.fen, "played": c.played, "rival": c.rival, "date": c.date, "board": Position::from_fen(&c.fen).map(|p| board(&p)).unwrap_or(Value::Null) })
        }) })
    }

    fn answer_card(&self, a: &Args) -> Result<Value, String> {
        let card = self.store.lock().unwrap().data.cards.iter().find(|c| c.id == a.id).cloned().ok_or("error-no-card")?;
        let p = Position::from_fen(&card.fen)?;
        // An empty answer means the player asked to see the solution.
        let (verdict, after) = if a.answer.is_empty() {
            let line = self.think(|engine| engine.search(&p, &[], Limits { nodes: REVIEW_NODES, ..Default::default() }, |_| {}));
            let best = *line.pv.first().ok_or("error-unfinished")?;
            (review::Verdict { correct: false, best: best.to_string(), best_san: pgn::san(&p, best), loss: 0.0, text: card.why.better.clone() }, board(&p))
        } else {
            let m = find(&p, &a.answer)?;
            (deep(|| review::judge(&p, m, REVIEW_NODES)), board(&p.play(m).unwrap()))
        };
        let mut store = self.store.lock().unwrap();
        let Some(c) = store.data.cards.iter_mut().find(|c| c.id == a.id) else { return Err("error-no-card".into()) };
        // Only the first answer of the day decides when it returns.
        let learned = if a.failed { false } else if verdict.correct {
            c.due = a.today + INTERVALS[c.step.min(INTERVALS.len() - 1)];
            c.step += 1;
            c.step > INTERVALS.len()
        } else { c.step = 0; c.due = a.today + 1; false };
        let back = c.due - a.today;
        if learned { store.data.cards.retain(|c| c.id != a.id); store.data.learned += 1; }
        store.save()?;
        Ok(json!({ "verdict": verdict, "after": after, "why": card.why, "back": back, "learned": learned }))
    }

    /// The theme with the most mistakes in the last ten reviewed games.
    fn weakest(data: &Data) -> Option<Theme> {
        let mut count: Vec<(Theme, usize)> = Vec::new();
        for m in data.games.iter().rev().filter_map(|g| g.review.as_ref()).take(10).flat_map(|r| &r.moments) {
            if m.why.theme == Theme::Posisi { continue; }
            match count.iter_mut().find(|x| x.0 == m.why.theme) { Some(x) => x.1 += 1, None => count.push((m.why.theme, 1)) }
        }
        count.into_iter().filter(|x| x.1 >= 2).max_by_key(|x| x.1).map(|x| x.0)
    }

    fn puzzle(&self, a: &Args) -> Result<Value, String> {
        let store = self.store.lock().unwrap();
        let d = &store.data;
        let mut random = play::Random(seed());
        let weak = Self::weakest(d).filter(|_| random.next() < 0.5);
        let fits = |p: &&Puzzle| if !a.theme.is_empty() { a.theme.split(',').any(|t| t == p.theme) } else { weak.is_none_or(|t| related(t).contains(&p.theme.as_str())) };
        let done: std::collections::HashSet<&str> = d.attempts.iter().map(|t| t.puzzle.as_str()).collect();
        let mut choice: Vec<&Puzzle> = puzzles().iter().filter(fits).filter(|p| !done.contains(p.id.as_str())).collect();
        if choice.is_empty() { choice = puzzles().iter().filter(fits).collect(); }
        choice.sort_by_key(|p| (p.rating - d.rating).abs());
        let near = choice.iter().take_while(|p| (p.rating - d.rating).abs() <= 120).count().max(12).min(choice.len());
        let puzzle = choice[(random.next() * near as f64) as usize % near];
        let p = Position::from_fen(&puzzle.fen)?;
        let after = p.play(find(&p, &puzzle.moves[0])?).unwrap();
        Ok(json!({ "id": puzzle.id, "before": puzzle.fen, "setup": puzzle.moves[0], "board": board(&after), "rating": d.rating, "side": after.side, "todayCount": d.attempts.iter().filter(|t| t.day == a.today).count(), "because": weak.filter(|_| a.theme.is_empty()) }))
    }

    /// `step` is the index of the expected move in the solution (1, 3, 5, ...).
    fn answer_puzzle(&self, a: &Args) -> Result<Value, String> {
        let puzzle = puzzles().iter().find(|p| p.id == a.id).ok_or("error-no-puzzle")?;
        if a.step % 2 == 0 || a.step >= puzzle.moves.len() { return Err("error-no-puzzle".into()); }
        let played = follow(&puzzle.fen, &puzzle.moves[..a.step])?;
        let p = played.last();
        let best = &puzzle.moves[a.step];
        let answer = find(p, if a.answer.is_empty() { best } else { &a.answer })?;
        let next = p.play(answer).unwrap();
        let mate = next.in_check() && legal(&next).is_empty();
        let correct = !a.answer.is_empty() && (a.answer == *best || mate);
        let finished = mate || a.step + 1 >= puzzle.moves.len();
        let mut out = json!({ "correct": correct, "best": best, "bestSan": pgn::san(p, find(p, best)?), "finished": correct && finished, "after": board(&next), "theme": puzzle.theme });
        if !correct {
            // Why it fails, checked by the engine.
            if !a.answer.is_empty() { out["text"] = json!(deep(|| review::judge(p, answer, REVIEW_NODES / 2)).text); }
        } else if !finished {
            let reply = find(&next, &puzzle.moves[a.step + 1])?;
            out["reply"] = json!(reply.to_string());
            out["board"] = board(&next.play(reply).unwrap());
        }
        // The first wrong move or the finished solution settles it, once.
        if !a.failed && (!correct || finished) {
            let mut store = self.store.lock().unwrap();
            let d = &mut store.data;
            let expected = 1.0 / (1.0 + 10f64.powf((puzzle.rating - d.rating) as f64 / 400.0));
            let k = if d.attempts.len() < 20 { 60.0 } else { 24.0 };
            let change = (k * (correct as u8 as f64 - expected)).round() as i32;
            d.rating = (d.rating + change).clamp(300, 2600);
            d.attempts.push(Attempt { day: a.today, puzzle: puzzle.id.clone(), theme: puzzle.theme.clone(), correct, rating: d.rating });
            out["change"] = json!(change);
            out["rating"] = json!(d.rating);
            store.save()?;
        }
        Ok(out)
    }

    fn progress(&self, a: &Args) -> Value {
        let store = self.store.lock().unwrap();
        let d = &store.data;
        let reviewed: Vec<(&Game, &review::Review)> = d.games.iter().filter_map(|g| g.review.as_ref().map(|r| (g, r))).collect();
        let recent = &reviewed[reviewed.len().saturating_sub(10)..];
        let before = &reviewed[reviewed.len().saturating_sub(20)..reviewed.len().saturating_sub(10)];
        let count = |set: &[(&Game, &review::Review)], theme: Theme| set.iter().flat_map(|x| &x.1.moments).filter(|m| m.why.theme == theme).count();
        let skills: Vec<Value> = [Theme::BidakGratis, Theme::UntungTerlewat, Theme::Garpu, Theme::Taktik, Theme::SkakmatTerlewat, Theme::KenaSkakmat, Theme::Posisi].into_iter().map(|theme| {
            let tries: Vec<&Attempt> = d.attempts.iter().rev().filter(|t| related(theme).contains(&t.theme.as_str())).take(20).collect();
            json!({ "theme": theme, "recent": count(recent, theme), "before": count(before, theme), "tries": tries.len(), "correct": tries.iter().filter(|t| t.correct).count(), "puzzles": related(theme).join(",") })
        }).collect();
        json!({
            "recentGames": recent.len(), "beforeGames": before.len(), "skills": skills,
            "accuracy": reviewed.iter().filter_map(|(g, r)| r.accuracy[g.side].map(|x| json!({ "id": g.id, "date": g.date, "value": x }))).collect::<Vec<_>>(),
            "rating": d.rating, "ratings": d.attempts.iter().map(|t| t.rating).collect::<Vec<_>>(),
            "learned": d.learned, "cards": d.cards.len(),
            "days": (0..28).rev().map(|back| { let day = a.today - back; d.games.iter().filter(|g| g.day == day).count() + d.attempts.iter().filter(|t| t.day == day).count() }).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests;
