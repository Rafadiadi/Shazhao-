// Plays through every screen: node tools/try-ui.mjs <folder for pictures> <chrome profile folder>  (needs the dev server and empty data)
import { open } from './browser.mjs';
const [, , out, profile] = process.argv;
const b = await open('http://127.0.0.1:5178/', profile);
const text = () => b.run('return document.getElementById("main").innerText');
try {
  await b.until('document.querySelector("h1")'); await b.shot(`${out}/1-beranda.png`);
  await b.click('Pilih lawan'); await b.until('document.querySelector(".levels")'); await b.shot(`${out}/2-lawan.png`);
  await b.click('Mulai partai'); await b.until('document.querySelector(".side")');
  await b.move('e2', 'e4', true); await b.until('document.body.innerText.includes("Giliranmu") && document.querySelectorAll(".moves button").length===2');
  await b.click('Minta petunjuk'); await b.until('document.querySelectorAll(".hints li").length===1'); await b.click('Bidak yang mana'); await b.click('Tunjukkan langkahnya'); await b.shot(`${out}/3-main.png`);
  await b.move('g1', 'f3', false); await b.until('document.querySelectorAll(".moves button").length===4');
  await b.click('Urungkan'); await b.until('document.querySelectorAll(".moves button").length===2');
  await b.click('Beranda'); await b.until('document.querySelector(".home")'); console.log('lanjut:', (await text()).split('\n')[0]);
  await b.click('Lanjutkan partai'); await b.until('document.querySelectorAll(".moves button").length===2');
  await b.click('Menyerah'); await b.run('document.querySelector("dialog .main").click()'); await b.until('document.body.innerText.includes("Kamu kalah")');
  await b.click('Ulasan'); await b.click('Ambil partai dari tempat lain'); await b.until('document.querySelector("textarea")');
  await b.run('document.querySelector("textarea").value="[White \\"Budi\\"]\\n[Black \\"Saya\\"]\\n[Date \\"2026.12.20\\"]\\n\\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 d6 6. Bg5 h6 7. Bh4 Qd7 8. Nc3 Qg4 9. h3 Qg6 10. Nh2 Qxg2+ 11. Kxg2 O-O 12. Nd5 Nxd5 13. exd5 1-0";document.querySelector("input[value=\\"1\\"]").checked=true');
  await b.shot(`${out}/4-ambil.png`); await b.click('Ulas partai');
  const t = Date.now(); await b.until('document.querySelector(".steps")', 60000); console.log('ulasan', Date.now() - t, 'ms'); await b.shot(`${out}/5-momen.png`);
  await b.click('Tunjukkan jawabannya'); await b.shot(`${out}/6-jawaban.png`); console.log(await text());
  await b.click('Seluruh partai'); await b.shot(`${out}/7-seluruh.png`);
  await b.click('Latihan'); await b.until('document.querySelector(".board")'); await b.wait(900); await b.shot(`${out}/8-soal.png`);
  await b.click('Tunjukkan jawabannya'); await b.until('document.body.innerText.includes("Soal berikutnya")');
  for (let i = 0; i < 4; i++) {
    await b.click('Soal berikutnya'); await b.wait(900);
    const id = await b.run('return document.querySelectorAll(".own").length'); if (!id) throw new Error('no moves offered');
    await b.click('Tunjukkan jawabannya');
  }
  await b.shot(`${out}/9-jawab.png`);
  await b.click('Perkembangan'); await b.until('document.querySelector("table")'); await b.shot(`${out}/10-perkembangan.png`);
  await b.click('Pengaturan'); await b.until('document.querySelector(".form")'); await b.shot(`${out}/11-pengaturan.png`);
  await b.click('Beranda'); await b.shot(`${out}/12-beranda.png`);
  await b.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 800, deviceScaleFactor: 1, mobile: false }); await b.shot(`${out}/13-sempit.png`);
  console.log('lebar halaman', await b.run('return document.documentElement.scrollWidth'));
} catch (e) { console.log('GAGAL', e.message); await b.shot(`${out}/gagal.png`); }
console.log('kesalahan:', b.errors); await b.close(); process.exit();
