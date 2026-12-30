# Shāzhāo 杀招

[Read this in English](README.en.md)

Aplikasi latihan catur gratis untuk Windows, dalam bahasa Indonesia dan Inggris. Tujuannya membuat pemain mengerti kesalahannya sendiri.

- **Main** melawan sembilan lawan bertingkat. Petunjuk hanya muncul kalau diminta, bertahap dari pertanyaan sampai langkahnya.
- **Ulasan** menunjukkan paling banyak tiga momen penting dalam satu partai. Kamu mencari langkah yang lebih baik dulu, baru melihat penjelasannya. Partai dari tempat lain bisa dibawa masuk sebagai PGN.
- **Latihan** mengulang kesalahanmu setelah 1, 3, 7, 16, dan 35 hari, ditambah 6.809 soal dari Lichess.
- **Perkembangan** menunjukkan jenis kesalahan yang paling sering dan apakah sudah membaik.

Tanpa akun, tanpa iklan, dan tanpa internet kecuali untuk memeriksa pembaruan. Data tersimpan di komputermu. Rinciannya ada di [halaman privasi](docs/privasi.md).

Jangan memakai aplikasi ini selagi bermain melawan orang di situs catur atau turnamen.

## Susunan kode

| Folder | Isi |
| --- | --- |
| `engine` | Aturan catur, pencarian, penilaian, penjelasan, ulasan, PGN. Juga program `shazhao-uci`, `tune`, dan `match`. |
| `core` | Data pemain, jadwal latihan, dan semua perintah yang dipakai halaman. |
| `app` | Jendela Windows (Tauri 2) dan pembaruan. |
| `ui` | Halaman: HTML, CSS, dan JavaScript tanpa kerangka kerja. |
| `tools` | Skrip data latihan dan percobaan tampilan. |

Engine ditulis sendiri. Penilaiannya memakai jaringan saraf kecil yang dilatih dari 74 juta posisi hasil engine ini bermain melawan dirinya sendiri, bukan dari penilaian engine lain. Cara mengukur kekuatannya ada di [docs/kekuatan.md](docs/kekuatan.md).

## Membangun

Diperlukan Rust dan Node.js di Windows. Rilis dibangun dengan `x86_64-pc-windows-gnullvm`, llvm-mingw, dan `RUSTFLAGS=-C target-feature=+crt-static`.

```
cargo test --release
cd app
npm install
npm run build
```

Installer yang ditandatangani memerlukan `TAURI_SIGNING_PRIVATE_KEY` dan `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Kuncinya tidak ada di repositori ini.

Untuk mengerjakan halaman di browser: `cargo run --release -p shazhao-core --bin dev -- <folder data>`, lalu buka http://127.0.0.1:5178.

## Menambah bahasa

Semua kalimat ada di `ui/lang`, satu berkas per bahasa. Salin `en.js`, terjemahkan, lalu daftarkan di `ui/js/text.js`. Kalimat dialog pembaruan ada di `words` dalam `app/src/main.rs`. `node tools/check-lang.mjs` memeriksa kalimat yang kurang.

## Lisensi

Kode: GPL-3.0-or-later. Sumber lain ada di [docs/sumber.md](docs/sumber.md).
