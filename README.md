<p align="center"><img src="docs/icon.png" width="96" alt=""></p>
<h1 align="center">Shāzhāo 杀招</h1>
<p align="center">Latihan catur gratis untuk Windows, dengan engine buatan sendiri. Kamu mencari sendiri langkah yang lebih baik, lalu membaca alasannya.</p>
<p align="center">
<a href="https://github.com/Rafadiadi/Shazhao-/releases/latest"><img src="https://img.shields.io/github/v/release/Rafadiadi/Shazhao-?label=versi" alt="Versi terbaru"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/lisensi-GPL--3.0-blue" alt="GPL 3.0"></a>
</p>
<p align="center"><a href="README.en.md">Read this in English</a></p>

![Ulasan menjelaskan mengapa langkah Qd7 kurang baik dan menunjukkan langkah g5](docs/gambar/review.png)

Shāzhāo (杀招) berarti langkah yang mematikan. Aplikasi ini tersedia dalam bahasa Indonesia dan Inggris. Tidak ada akun, iklan, atau langganan.

## Memasang di Windows

1. Buka [rilis terbaru](https://github.com/Rafadiadi/Shazhao-/releases/latest) dan unduh `Shazhao_…_x64-setup.exe` (sekitar 3 MB).
2. Jalankan. Installer belum punya sertifikat Windows, jadi Windows bisa menampilkan "Windows protected your PC". Pilih **More info**, lalu **Run anyway**.
3. Mulai bermain. Aplikasi berjalan tanpa internet dan bertanya dulu sebelum memasang versi baru.

Setiap partai yang selesai juga disimpan sebagai berkas PGN di folder Dokumen, Shazhao. Ini bisa dimatikan di Pengaturan.

## Isinya

- **Main** melawan sembilan lawan bertingkat. Petunjuk hanya muncul kalau diminta: pertama sebuah pertanyaan, lalu bidaknya, baru langkahnya.
- **Jam catur:** bullet (1+0, 2+1), blitz (3+2, 5+0), rapid (10+0, 15+10), atau tanpa jam. Petunjuk tersedia di rapid dan tanpa jam. Ulasannya juga menunjukkan ke mana waktumu habis dan langkah mana yang terlalu buru-buru.
- **Ulasan** menunjukkan paling banyak tiga momen penting dalam satu partai. Kamu mencari langkah yang lebih baik dulu, baru melihat penjelasannya. Partai dari Chess.com, Lichess, atau Crescendo bisa dibawa masuk sebagai PGN.
- **Latihan** mengulang kesalahanmu sendiri setelah 1, 3, 7, 16, dan 35 hari. Ada juga 6.809 soal dalam 15 tema, dengan tingkat 400 sampai 2199.
- **Perkembangan** menunjukkan jenis kesalahan yang paling sering dan apakah sudah membaik.
- **Papan** bisa dipakai dengan tetikus atau papan ketik: tombol panah, Enter, dan Escape.

| Memilih lawan | Petunjuk bertahap |
| --- | --- |
| ![Daftar sembilan lawan dengan angka kekuatannya](docs/gambar/opponents.png) | ![Petunjuk dari pertanyaan sampai langkahnya](docs/gambar/hints.png) |

## Lawan dan kekuatannya

| Lawan | Kekuatan | Cara bermain |
| --- | --- | --- |
| Anak Tangga | di bawah 900 | Sering lupa menjaga bidaknya |
| Warung Kopi | di bawah 900 | Suka menangkap yang gratis, jarang memikirkan jawabanmu |
| Teman Kos | di bawah 900 | Melihat ancaman langsung, masih mudah dijebak |
| Juara Kelas | 1000 | Lebih jarang memberi bidak gratis |
| Anak Klub | 1200 | Paham taktik dasar dan menghukum kesalahan besar |
| Juara Kota | 1450 | Rapi dan sabar |
| Calon Master | 1950 | Jarang salah hitung |
| Master | 2350 | Menghitung jauh dan hampir tidak memberi apa-apa |
| Shāzhāo | 2800 | Engine dengan kekuatan penuh |

Angka ini perkiraan dari pertandingan antar-engine, bukan rating Chess.com, Lichess, atau FIDE. Cara mengukur dan ketidakpastiannya ada di [docs/kekuatan.md](docs/kekuatan.md).

## Engine

Engine ditulis khusus untuk aplikasi ini dalam Rust. Tidak ada engine lain di dalamnya.

- **Pencarian:** alpha-beta dengan pendalaman bertahap dan tabel transposisi, memakai beberapa inti sekaligus.
- **Penilaian:** jaringan saraf kecil (768 masukan, 256 neuron untuk tiap sisi, 8 keluaran menurut jumlah bidak), 402 KB.
- **Data latihan:** 74 juta posisi dari permainan engine melawan dirinya sendiri. Penilaian engine lain tidak dipakai.
- **Hasil:** jaringan ini menambah 196 Elo dibanding penilaian sebelumnya dalam 200 partai.

Stockfish hanya dipakai sebagai lawan ukur di luar aplikasi. Teknik yang dipakai sudah umum di dunia engine catur; kode dan jaringannya dibuat untuk proyek ini.

## Susunan

```mermaid
flowchart LR
  subgraph App[Jendela Windows]
    UI[ui<br>halaman dan dua bahasa]
    Shell[app<br>Tauri 2, pembaruan]
  end
  UI --> Shell
  Shell --> Core[core<br>data pemain, jadwal latihan, soal]
  subgraph Engine[engine]
    Coach[coach.rs<br>penjelasan dan petunjuk]
    Review[review.rs<br>momen penting]
    Play[play.rs<br>sembilan lawan]
    Search[search.rs<br>pencarian]
    Net[net.rs<br>jaringan saraf]
  end
  Core --> Coach & Review & Play
  Coach & Review & Play --> Search
  Search --> Net
  Shell -. memeriksa versi baru .-> GitHub[GitHub Releases]
```

| Folder | Isi |
| --- | --- |
| `engine` | Aturan catur, pencarian, penilaian, penjelasan, ulasan, dan PGN |
| `core` | Data pemain, jadwal latihan, dan semua perintah yang dipakai halaman |
| `app` | Jendela Windows (Tauri 2) dan pembaruan |
| `ui` | Halaman: HTML, CSS, dan JavaScript tanpa kerangka kerja |
| `tools` | Skrip data latihan dan percobaan tampilan |

## Privasi

Partai, latihan, dan pengaturanmu tersimpan di komputermu. Internet hanya dipakai untuk memeriksa dan mengunduh pembaruan dari GitHub, dan pemeriksaan itu bisa dimatikan. Rinciannya ada di [halaman privasi](docs/privasi.md).

## Pengembangan

Diperlukan Rust dan Node.js di Windows.

```sh
git clone https://github.com/Rafadiadi/Shazhao-.git
cd Shazhao-
cargo test --release         # aturan, pencarian, ulasan, data pemain
node tools/check-lang.mjs    # kalimat yang belum diterjemahkan
```

Untuk mengerjakan halaman di browser, jalankan `cargo run --release -p shazhao-core --bin dev -- <folder data>`, lalu buka http://127.0.0.1:5178.

### Aplikasi Windows

```sh
cd app
npm install
npm run build
```

`TAURI_SIGNING_PRIVATE_KEY` dan `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` harus diisi. Kuncinya tidak ada di repositori ini; tanpa kunci itu, pakai pasangan kunci dan alamat pembaruanmu sendiri di `app/tauri.conf.json`. Rilis dibangun dengan `x86_64-pc-windows-gnullvm`, llvm-mingw, dan `RUSTFLAGS=-C target-feature=+crt-static`.

Untuk menerbitkan versi, naikkan angkanya di `Cargo.toml` dan `app/tauri.conf.json`, bangun, lalu lampirkan installer dan `latest.json` berisi tanda tangan dari berkas `.sig` ke rilis GitHub.

### Engine dan jaringan saraf

`cargo build --release -p shazhao-engine --bins` membuat program berikut:

| Program | Kegunaan |
| --- | --- |
| `shazhao-uci` | Engine untuk program catur lain yang mendukung UCI |
| `selfplay` | Membuat data latihan dari permainan melawan diri sendiri |
| `train` | Melatih jaringan dari data itu |
| `match` | Mengadu dua engine dan menghitung selisih Elo |
| `tune` | Menyetel penilaian klasik dari partai manusia |

```sh
selfplay data.bin <juta posisi> <inti> <simpul per langkah> <angka acak>
train engine/net.bin <putaran> <inti> data.bin
```

Jaringan baru dipasang hanya kalau menang dari yang lama dalam pertandingan.

### Menambah bahasa

Semua kalimat ada di `ui/lang`, satu berkas untuk setiap bahasa. Salin `en.js`, terjemahkan, lalu tambahkan ke daftar di `ui/js/text.js`. Dialog pembaruan ada di `words` dalam `app/src/main.rs`.

## Bermain jujur

Shāzhāo dibuat untuk latihan. Jangan memakainya selagi bermain melawan orang di situs catur atau turnamen.

## Lisensi

GPL-3.0-or-later, lihat [LICENSE](LICENSE). Gambar bidak, soal, dan huruf punya lisensinya sendiri; daftarnya ada di [docs/sumber.md](docs/sumber.md). Shāzhāo tidak berafiliasi dengan Chess.com, Lichess, atau Stockfish.
