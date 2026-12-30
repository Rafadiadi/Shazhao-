use super::*;

fn fresh(name: &str) -> Core {
    let folder = std::env::temp_dir().join(format!("shazhao-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    Core::new(folder.join("data"), folder.join("documents"))
}
fn ask(core: &Core, name: &str, args: Value) -> Value { core.call(name, args, &|_| {}).unwrap_or_else(|e| panic!("{name}: {e}")) }

#[test]
fn a_mistake_travels_from_game_to_exercise() {
    let core = fresh("cards");
    assert_eq!(ask(&core, "home", json!({ "today": 100 }))["next"], "play");
    let id = ask(&core, "import", json!({ "today": 100, "side": 1, "pgn": "[White \"A\"]\n[Black \"B\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 d6 6. Bg5 h6 7. Bh4 Qd7 8. Nc3 Qg4 9. h3 Qg6 10. Nh2 Qxg2+ 11. Kxg2 O-O 12. Nd5 Nxd5 13. exd5 1-0" }))["id"].clone();
    assert_eq!(ask(&core, "home", json!({ "today": 100 }))["next"], "review");
    let review = ask(&core, "review", json!({ "today": 100, "id": id }));
    let moments = review["review"]["moments"].as_array().unwrap().len();
    assert!((1..=3).contains(&moments));
    // Not today, but tomorrow.
    assert!(ask(&core, "card", json!({ "today": 100 }))["card"].is_null());
    let card = ask(&core, "card", json!({ "today": 101 }));
    assert_eq!(card["left"], moments);
    let id = card["card"]["id"].clone();
    // Asking for the solution counts as not knowing it.
    let shown = ask(&core, "answer_card", json!({ "today": 101, "id": id, "answer": "" }));
    assert_eq!((shown["verdict"]["correct"].clone(), shown["back"].clone()), (json!(false), json!(1)));
    let best = shown["verdict"]["best"].clone();
    for (day, back) in [(102, 1), (103, 3), (106, 7), (113, 16), (129, 35)] {
        let right = ask(&core, "answer_card", json!({ "today": day, "id": id, "answer": best }));
        assert_eq!((right["verdict"]["correct"].clone(), right["back"].clone()), (json!(true), json!(back)), "day {day}");
    }
    assert_eq!(ask(&core, "answer_card", json!({ "today": 164, "id": id, "answer": best }))["learned"], true);
}

#[test]
fn games_are_played_kept_and_saved() {
    let core = fresh("play");
    let mut moves: Vec<String> = vec!["e2e4".into()];
    let reply = ask(&core, "reply", json!({ "moves": moves, "level": 3 }));
    moves.push(reply["move"].as_str().unwrap().into());
    ask(&core, "keep", json!({ "level": 3, "side": 0, "moves": moves }));
    assert_eq!(ask(&core, "home", json!({}))["next"], "continue");
    assert!(core.call("finish", json!({ "level": 3, "moves": moves }), &|_| {}).is_err());
    let end = ask(&core, "finish", json!({ "level": 3, "side": 0, "moves": moves, "resigned": true, "date": "2026-12-29" }));
    assert_eq!((end["result"].clone(), end["saved"].clone()), (json!("0-1"), json!(true)));
    let file = std::fs::read_dir(core.games_folder()).unwrap().next().unwrap().unwrap().path();
    assert_eq!(pgn::parse(&std::fs::read_to_string(file).unwrap()).unwrap().moves.len(), 2);
    let again = Core::new(core.games_folder().parent().unwrap().parent().unwrap().join("data"), PathBuf::new());
    assert_eq!(ask(&again, "games", json!({})).as_array().unwrap().len(), 1);
    let fool = ["f2f3", "e7e5", "g2g4", "d8h4"];
    assert_eq!(ask(&core, "position", json!({ "moves": fool }))["over"]["result"], "0-1");
    assert_eq!(ask(&core, "hint", json!({ "moves": fool[..3] }))["hints"].as_array().unwrap().len(), 3);
}

#[test]
fn every_puzzle_can_be_solved() {
    for p in puzzles() { follow(&p.fen, &p.moves).unwrap_or_else(|e| panic!("{}: {e}", p.id)); assert_eq!(p.moves.len() % 2, 0, "{}", p.id); }
    let core = fresh("puzzles");
    let shown = ask(&core, "puzzle", json!({ "today": 5, "theme": "mateIn2" }));
    let puzzle = puzzles().iter().find(|p| p.id == shown["id"]).unwrap();
    let mut last = Value::Null;
    for step in (1..puzzle.moves.len()).step_by(2) { last = ask(&core, "answer_puzzle", json!({ "today": 5, "id": puzzle.id, "step": step, "answer": puzzle.moves[step] })); }
    assert!(last["finished"] == true && last["change"].as_i64().unwrap() > 0);
    assert_eq!(ask(&core, "home", json!({ "today": 5 }))["solvedToday"], 1);
    assert_eq!(ask(&core, "progress", json!({ "today": 5 }))["ratings"].as_array().unwrap().len(), 1);
}

#[test]
fn unreadable_data_is_set_aside() {
    let folder = std::env::temp_dir().join(format!("shazhao-test-broken-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("data.json"), "{oops").unwrap();
    let core = Core::new(folder.clone(), PathBuf::new());
    ask(&core, "settings", json!({ "settings": { "name": "  Ana  " } }));
    assert_eq!(std::fs::read_to_string(folder.join("data-rusak.json")).unwrap(), "{oops");
    assert_eq!(ask(&Core::new(folder, PathBuf::new()), "settings", json!({}))["name"], "Ana");
}

#[test]
fn reviews_from_version_0_1_still_open() {
    let old = r#"{"theme":"garpu","title":"Kena garpu","text":"Kuda ke c2.","better":"Raja ke e2.","squares":["c2"]}"#;
    let why: coach::Explanation = serde_json::from_str(old).unwrap();
    assert_eq!(why.title, coach::Say::Plain("Kena garpu".into()));
    assert_eq!(serde_json::to_string(&why).unwrap(), old);
}

#[test]
fn players_from_version_0_1_keep_indonesian() {
    let folder = std::env::temp_dir().join(format!("shazhao-test-language-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("data.json"), r#"{"settings":{"name":"Ana"}}"#).unwrap();
    let core = Core::new(folder.clone(), PathBuf::new());
    assert_eq!(core.language(), "id");
    // Following the system is a choice of its own and stays.
    ask(&core, "settings", json!({ "settings": { "name": "Ana", "language": "" } }));
    assert_eq!(Core::new(folder, PathBuf::new()).language(), "");
    assert_eq!(fresh("language").language(), "");
}

#[test]
fn clocks_count_and_decide_games() {
    let clock = Clock::parse("3+2").unwrap();
    // The first two moves are free; later ones cost their time and earn two seconds.
    assert_eq!(clock.left(&[9000, 9000, 5000, 1000, 3000], 0), 180_000 - 5000 - 3000 + 4000);
    assert_eq!(clock.left(&[9000, 9000, 5000, 1000, 3000], 1), 180_000 - 1000 + 2000);
    assert_eq!(["1+0", "2+1", "3+2"].map(|t| Clock::parse(t).unwrap().bullet()), [true, true, false]);
    assert_eq!(["", "5", "0+5", "x+1", "-3+0"].map(Clock::parse), [None; 5]);
    // The opponent never spends more than it has.
    let hurry = Clock::parse("1+0").unwrap();
    for spent in [59_000, 59_900, 70_000] { assert!(hurry.pace(&[0, 0, spent, 1000], 1.0) <= 130); }

    let core = fresh("clock");
    let moves = ["e2e4", "e7e5", "g1f3"];
    ask(&core, "keep", json!({ "level": 9, "side": 0, "moves": moves, "tempo": "1+0", "spent": [0, 0, 800], "used": 300 }));
    let current = ask(&core, "home", json!({}))["current"].clone();
    assert_eq!((current["tempo"].clone(), current["used"].clone(), current["spent"][2].clone()), (json!("1+0"), json!(300), json!(800)));
    let start = std::time::Instant::now();
    let reply = ask(&core, "reply", json!({ "level": 9, "moves": moves, "tempo": "1+0", "spent": [0, 0, 800] }));
    assert!(reply["pace"].as_u64().unwrap() < 2000 && start.elapsed().as_millis() < 3000);
    // Black is to move, so Black's flag falls and White wins.
    let end = ask(&core, "finish", json!({ "level": 9, "side": 0, "moves": moves, "tempo": "1+0", "spent": [0, 0, 800], "flagged": true, "date": "2026-12-30" }));
    assert_eq!((end["result"].clone(), end["reason"].clone()), (json!("1-0"), json!("over-time")));
    let file = std::fs::read_dir(core.games_folder()).unwrap().next().unwrap().unwrap().path();
    assert!(std::fs::read_to_string(file).unwrap().contains("[TimeControl \"60+0\"]"));
    assert_eq!(ask(&core, "levels", json!({}))["tempo"], "1+0");
    assert_eq!(ask(&core, "review", json!({ "id": end["id"] }))["game"]["spent"][2], 800);
    // Without a clock no flag can fall.
    assert!(core.call("finish", json!({ "level": 9, "moves": moves, "flagged": true }), &|_| {}).is_err());
}

#[test]
fn games_from_before_the_clock_still_open() {
    let old: Data = serde_json::from_str(r#"{"current":{"level":2,"side":0,"moves":["e2e4"]},"games":[{"id":"1","date":"2026-12-29","day":1,"white":"A","black":"B","side":0,"level":2,"start":"","moves":["e2e4"],"result":"1-0","review":null}]}"#).unwrap();
    assert!(old.current.unwrap().tempo.is_empty() && old.games[0].spent.is_empty());
}
