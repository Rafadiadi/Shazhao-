<p align="center"><img src="docs/icon.png" width="96" alt=""></p>
<h1 align="center">Shāzhāo 杀招</h1>
<p align="center">A free chess trainer for Windows with an engine of its own. You look for the better move yourself, then read why it works.</p>
<p align="center">
<a href="https://github.com/Rafadiadi/Shazhao-/releases/latest"><img src="https://img.shields.io/github/v/release/Rafadiadi/Shazhao-" alt="Latest release"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="GPL 3.0"></a>
</p>
<p align="center"><a href="README.md">Baca dalam bahasa Indonesia</a></p>

![A review explains why Qd7 was weak and shows the move g5](docs/images/review.png)

Shāzhāo (杀招) means a deadly move. The app is available in English and Indonesian. There are no accounts, ads, or subscriptions.

## Install on Windows

1. Open the [latest release](https://github.com/Rafadiadi/Shazhao-/releases/latest) and download `Shazhao_…_x64-setup.exe` (about 3 MB).
2. Run it. The installer has no Windows certificate yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**.
3. Play. The app works offline and asks before it installs a new version.

Every finished game is also saved as a PGN file in your Documents folder, under Shazhao. You can turn this off in Settings.

## What it does

- **Play** against nine opponents of rising strength. Hints appear only when you ask: first a question, then the piece, then the move.
- **Chess clocks:** bullet (1+0, 2+1), blitz (3+2, 5+0), rapid (10+0, 15+10), or no clock. Hints are available in rapid and without a clock. The review also shows where your time went and which moves were rushed.
- **Review** shows at most three key moments of a game. You look for the better move first and see the explanation after. Games from Chess.com, Lichess, or Crescendo can be brought in as PGN.
- **Practice** repeats your own mistakes after 1, 3, 7, 16, and 35 days. There are also 6,809 puzzles in 15 themes, rated 400 to 2199.
- **Progress** shows which kinds of mistakes you make most and whether they are getting rarer.
- **The board** works with a mouse or the keyboard: arrow keys, Enter, and Escape.

| Choosing an opponent | Hints, step by step |
| --- | --- |
| ![The nine opponents with their strength](docs/images/opponents.png) | ![Hints from a question to the move](docs/images/hints.png) |

## Opponents and their strength

| Opponent | Strength | How it plays |
| --- | --- | --- |
| First Steps | below 900 | Often forgets to guard its pieces |
| Coffee Break | below 900 | Likes free pieces, rarely thinks about your reply |
| Roommate | below 900 | Notices direct threats, still easy to trap |
| Class Champion | 1000 | Gives fewer pieces away |
| Club Player | 1200 | Knows the basic tactics and punishes big mistakes |
| City Champion | 1450 | Tidy and patient |
| Candidate | 1950 | Rarely miscalculates |
| Master | 2350 | Looks far ahead and gives almost nothing away |
| Shāzhāo | 2800 | The engine at full strength |

These numbers are estimates from matches between engines, not Chess.com, Lichess, or FIDE ratings. The method and its uncertainty are described in [docs/kekuatan.md](docs/kekuatan.md) (Indonesian).

## The engine

The engine was written in Rust for this app. There is no other engine inside.

- **Search:** iterative deepening alpha-beta with a transposition table, on several cores at once.
- **Evaluation:** a small neural network (768 inputs, 256 neurons for each side, 8 outputs chosen by the number of pieces), 402 KB.
- **Training data:** 74 million positions from the engine's games against itself. No other engine's scores were used.
- **Result:** the network gained 196 Elo over the previous evaluation in 200 games.

Stockfish is used only outside the app, as an opponent to measure against. The techniques are well known among chess engines; the code and the network were made for this project.

## How it is built

```mermaid
flowchart LR
  subgraph App[Windows app]
    UI[ui<br>pages in two languages]
    Shell[app<br>Tauri 2, updates]
  end
  UI --> Shell
  Shell --> Core[core<br>player data, practice schedule, puzzles]
  subgraph Engine[engine]
    Coach[coach.rs<br>explanations and hints]
    Review[review.rs<br>key moments]
    Play[play.rs<br>nine opponents]
    Search[search.rs<br>search]
    Net[net.rs<br>neural network]
  end
  Core --> Coach & Review & Play
  Coach & Review & Play --> Search
  Search --> Net
  Shell -. checks for a new version .-> GitHub[GitHub Releases]
```

| Folder | Contents |
| --- | --- |
| `engine` | Rules, search, evaluation, explanations, review, and PGN |
| `core` | Player data, the practice schedule, and every command the pages use |
| `app` | The Windows app (Tauri 2) and updates |
| `ui` | The pages: HTML, CSS, and JavaScript without a framework |
| `tools` | Scripts for training data and for trying the pages |

## Privacy

Your games, exercises, and settings stay on your computer. The internet is used only to check for updates and download them from GitHub, and you can turn that check off. See the [privacy page](docs/privacy.md).

## Development

You need Rust and Node.js on Windows.

```sh
git clone https://github.com/Rafadiadi/Shazhao-.git
cd Shazhao-
cargo test --release         # rules, search, review, player data
node tools/check-lang.mjs    # sentences without a translation
```

To work on the pages in a browser, run `cargo run --release -p shazhao-core --bin dev -- <data folder>` and open http://127.0.0.1:5178.

### Windows app

```sh
cd app
npm install
npm run build
```

`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` must be set. The key is not in this repository; without it, use your own key pair and update address in `app/tauri.conf.json`. Releases are built with `x86_64-pc-windows-gnullvm`, llvm-mingw, and `RUSTFLAGS=-C target-feature=+crt-static`.

To publish a version, raise it in `Cargo.toml` and `app/tauri.conf.json`, build, and attach the installer and a `latest.json` with the signature from the `.sig` file to a GitHub release.

### Engine and network

`cargo build --release -p shazhao-engine --bins` makes these programs:

| Program | Purpose |
| --- | --- |
| `shazhao-uci` | The engine, for other chess programs that support UCI |
| `selfplay` | Makes training data from games against itself |
| `train` | Trains the network on that data |
| `match` | Plays two engines against each other and estimates the Elo difference |
| `tune` | Tunes the classical evaluation on human games |

```sh
selfplay data.bin <million positions> <threads> <nodes per move> <seed>
train engine/net.bin <epochs> <threads> data.bin
```

A new network is installed only if it beats the old one in a match.

### Adding a language

All sentences are in `ui/lang`, one file per language. Copy `en.js`, translate it, and add it to the list in `ui/js/text.js`. The update dialogs are in `words` in `app/src/main.rs`.

## Fair play

Shāzhāo is for training. Do not use it while playing against people on chess sites or in tournaments.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). The piece graphics, puzzles, and fonts have their own licenses, listed in [docs/sumber.md](docs/sumber.md) (Indonesian). Shāzhāo is not affiliated with Chess.com, Lichess, or Stockfish.
