# Mengukur kekuatan

Lawan ukurnya Stockfish 19 dengan `UCI_LimitStrength`, 60 ms per langkah, pembukaan delapan setengah-langkah dari partai manusia, setiap pembukaan dimainkan dua kali. Stockfish hanya dipakai sebagai lawan ukur. Ia tidak ada di aplikasi dan penilaiannya tidak dipakai untuk melatih apa pun.

| Lawan | Diukur melawan | Partai | Skor | Perkiraan | Ditulis di aplikasi |
| --- | --- | --- | --- | --- | --- |
| Juara Kelas | 1320 | 80 | 11,2% | 960 | 950 |
| Anak Klub | 1320 | 80 | 19,4% | 1070 | 1100 |
| Juara Kota | 1400 | 80 | 57,5% | 1450 | 1450 |
| Calon Master | 1850 | 80 | 47,5% | 1830 | 1850 |
| Master | 2300 | 60 | 48,3% | 2290 | 2300 |
| Shāzhāo, 4 inti | 2850 | 50 | 15,0% | 2550 | 2600 |

Pencarian sebelumnya dengan satu inti mendapat 57,5% melawan 2600 dan 20,8% melawan 2800 (60 partai masing-masing). Ketidakpastian setiap baris sekitar ±80 sampai ±130.

Tiga lawan pertama lebih lemah daripada batas bawah Stockfish. Jaraknya diukur satu sama lain: +176, +217, dan +191 dari Anak Tangga sampai Juara Kelas (150 partai setiap pasang).

Angka-angka ini berlaku untuk pertandingan antar-engine dan bukan rating Chess.com, Lichess, atau FIDE.

Mengulang pengukuran: `match "<program a>" "<program b>" partai.txt <jumlah> <pekerja> "go movetime 60" "<opsi a>" "<opsi b>"`. Berkas partai dibuat oleh `tools/training-games.py`.
