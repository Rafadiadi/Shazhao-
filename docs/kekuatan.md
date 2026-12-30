# Mengukur kekuatan

Lawan ukurnya Stockfish 19 dengan `UCI_LimitStrength`, 60 ms per langkah, pembukaan delapan setengah-langkah dari partai manusia, setiap pembukaan dimainkan dua kali. Stockfish hanya dipakai sebagai lawan ukur. Ia tidak ada di aplikasi dan penilaiannya tidak dipakai untuk melatih apa pun.

| Lawan | Diukur melawan | Partai | Skor | Perkiraan | Ditulis di aplikasi |
| --- | --- | --- | --- | --- | --- |
| Juara Kelas | 1320 | 160 | 15,3% | 1020 | 1000 |
| Anak Klub | 1320 | 200 | 35,8% | 1220 | 1200 |
| Juara Kota | 1450 | 80 | 52,5% | 1470 | 1450 |
| Calon Master | 1850 | 80 | 61,3% | 1930 | 1950 |
| Master | 2300 | 80 | 60,0% | 2370 | 2350 |
| Shāzhāo, 4 inti | 2850 | 60 | 40,0% | 2780 | 2800 |
| Shāzhāo, 4 inti | 3000 | 60 | 25,0% | 2810 | 2800 |

Ketidakpastian setiap baris sekitar ±60 sampai ±120.

Penilaian jaringan saraf (sejak 0.3.0) menang dari penilaian sebelumnya dengan +131 =40 −29 dalam 200 partai satu inti, yaitu +196 Elo (95%: +151 sampai +247). Jaringannya dilatih 20 putaran pada 74 juta posisi dari permainan engine melawan dirinya sendiri.

Tiga lawan pertama lebih lemah daripada batas bawah Stockfish. Jaraknya diukur satu sama lain: +203, +200, dan +179 dari Anak Tangga sampai Juara Kelas (150 partai setiap pasang).

Angka-angka ini berlaku untuk pertandingan antar-engine dan bukan rating Chess.com, Lichess, atau FIDE.

Mengulang pengukuran: `match "<program a>" "<program b>" partai.txt <jumlah> <pekerja> "go movetime 60" "<opsi a>" "<opsi b>"`. Berkas partai dibuat oleh `tools/training-games.py`.
