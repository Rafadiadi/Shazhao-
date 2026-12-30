# Shāzhāo 杀招

[Baca dalam bahasa Indonesia](README.md)

A free chess trainer for Windows, in English and Indonesian. It is made to help you understand your own mistakes.

- **Play** against nine opponents of rising strength. Hints appear only when you ask, and go step by step from a question to the move itself.
- **Review** shows at most three key moments of a game. You look for the better move first and see the explanation after. Games from elsewhere can be brought in as PGN.
- **Practice** repeats your mistakes after 1, 3, 7, 16, and 35 days, with 6,809 puzzles from Lichess.
- **Progress** shows which kinds of mistakes you make most and whether they are getting rarer.

No account, no ads, and no internet except to check for updates. Your data stays on your computer; see the [privacy page](docs/privacy.md).

Do not use this app while playing against people on chess sites or in tournaments.

## Code

| Folder | Contents |
| --- | --- |
| `engine` | Rules, search, evaluation, explanations, review, PGN. Also the programs `shazhao-uci`, `tune`, and `match`. |
| `core` | Player data, the practice schedule, and every command the pages use. |
| `app` | The Windows app (Tauri 2) and updates. |
| `ui` | The pages: HTML, CSS, and JavaScript without a framework. |
| `tools` | Scripts for training data and for trying the pages. |

The engine was written for this app. Its evaluation is a small neural network trained on 74 million positions from the engine's games against itself, not on another engine's scores. How its strength is measured is described in [docs/kekuatan.md](docs/kekuatan.md) (Indonesian).

## Building

You need Rust and Node.js on Windows. Releases are built with `x86_64-pc-windows-gnullvm`, llvm-mingw, and `RUSTFLAGS=-C target-feature=+crt-static`.

```
cargo test --release
cd app
npm install
npm run build
```

A signed installer needs `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The key is not in this repository.

To work on the pages in a browser, run `cargo run --release -p shazhao-core --bin dev -- <data folder>` and open http://127.0.0.1:5178.

## Adding a language

All sentences are in `ui/lang`, one file per language. Copy `en.js`, translate it, and add it to the list in `ui/js/text.js`. The update dialogs are in `words` in `app/src/main.rs`. `node tools/check-lang.mjs` reports missing sentences.

## License

Code: GPL-3.0-or-later. Other sources are listed in [docs/sumber.md](docs/sumber.md).
