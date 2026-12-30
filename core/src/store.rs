//! The player's data: one JSON file, replaced as a whole so that a power cut
//! never leaves half a file.

use serde::{Deserialize, Serialize};
use shazhao_engine::{coach::Explanation, review::Review};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings { pub name: String, pub language: String, pub sound: bool, pub coordinates: bool, pub show_moves: bool, pub save_games: bool }
impl Default for Settings { fn default() -> Settings { Settings { name: String::new(), language: String::new(), sound: true, coordinates: true, show_moves: true, save_games: true } } }

#[derive(Clone, Serialize, Deserialize)]
pub struct Current { pub level: usize, pub side: usize, pub moves: Vec<String>,
    /// As in `Game`.
    #[serde(default)] pub tempo: String, #[serde(default)] pub spent: Vec<u32>,
    /// Milliseconds already used for the move being thought about.
    #[serde(default)] pub used: u32 }

#[derive(Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String, pub date: String, pub day: i64, pub white: String, pub black: String,
    /// The player's side, 0 White, 1 Black.
    pub side: usize,
    /// 0 for imported games.
    pub level: usize,
    /// Empty for the usual starting position.
    pub start: String, pub moves: Vec<String>, pub result: String, pub review: Option<Review>,
    /// Such as "5+0", empty without a clock, and the milliseconds each move took.
    #[serde(default)] pub tempo: String, #[serde(default)] pub spent: Vec<u32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Card { pub id: String, pub game: String, pub fen: String, pub played: String, pub why: Explanation, pub due: i64, pub step: usize, pub rival: String, pub date: String }

#[derive(Clone, Serialize, Deserialize)]
pub struct Attempt { pub day: i64, pub puzzle: String, pub theme: String, pub correct: bool, pub rating: i32 }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Data { pub settings: Settings, pub current: Option<Current>, pub games: Vec<Game>, pub cards: Vec<Card>, pub attempts: Vec<Attempt>, pub rating: i32, pub learned: usize, pub last_id: u64 }
impl Default for Data { fn default() -> Data { Data { settings: Settings::default(), current: None, games: vec![], cards: vec![], attempts: vec![], rating: 800, learned: 0, last_id: 0 } } }

pub struct Store { pub data: Data, file: PathBuf }

impl Store {
    pub fn open(folder: PathBuf) -> Store {
        let file = folder.join("data.json");
        let data = match std::fs::read(&file) {
            Err(_) => Data::default(),
            Ok(bytes) => serde_json::from_slice::<Data>(&bytes).map(|mut data| {
                // Version 0.1 spoke only Indonesian: whoever used it keeps that.
                let known = serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|v| v["settings"]["language"].is_string());
                if !known { data.settings.language = "id".into(); }
                data
            }).unwrap_or_else(|_| {
                // Never overwrite something unreadable: keep it beside the new file.
                let _ = std::fs::rename(&file, folder.join("data-rusak.json"));
                Data::default()
            }),
        };
        Store { data, file }
    }

    pub fn new_id(&mut self) -> String { self.data.last_id += 1; self.data.last_id.to_string() }

    pub fn save(&self) -> Result<(), String> {
        let work = || -> std::io::Result<()> {
            std::fs::create_dir_all(self.file.parent().unwrap())?;
            let fresh = self.file.with_extension("new");
            let mut out = std::fs::File::create(&fresh)?;
            std::io::Write::write_all(&mut out, &serde_json::to_vec(&self.data)?)?;
            out.sync_all()?;
            drop(out);
            std::fs::rename(&fresh, &self.file)
        };
        work().map_err(|e| format!("error-save|{e}"))
    }
}
