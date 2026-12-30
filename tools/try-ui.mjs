// Plays through every screen in one language:
//   node tools/try-ui.mjs <folder for pictures> <chrome profile folder> [id|en] [server port] [chrome port]  (needs the dev server and empty data)
import { open } from './browser.mjs';
const [, , out, profile, language = 'id', server = '5178', port = '9333'] = process.argv;
const { text: words } = await import(`../ui/lang/${language}.js`);
const other = await import(`../ui/lang/${language === 'id' ? 'en' : 'id'}.js`);
const b = await open(`http://127.0.0.1:${server}/`, profile, { language: language === 'id' ? 'id-ID' : 'fr-FR', port });
const text = () => b.run('return document.getElementById("main").innerText');
try {
  await b.until('document.querySelector("h1")'); await b.shot(`${out}/1-beranda.png`);
  await b.click(words['home-play-go']); await b.until('document.querySelector(".levels")'); await b.shot(`${out}/2-lawan.png`);
  await b.click(words['pick-start']); await b.until('document.querySelector(".side")');
  await b.move('e2', 'e4', true); await b.until(`document.body.innerText.includes(${JSON.stringify(words['play-turn'])}) && document.querySelectorAll(".moves button").length===2`);
  await b.click(words['hint-ask-1']); await b.until('document.querySelectorAll(".hints li").length===1'); await b.click(words['hint-ask-2']); await b.click(words['hint-ask-3']); await b.shot(`${out}/3-main.png`);
  await b.move('g1', 'f3', false); await b.until('document.querySelectorAll(".moves button").length===4');
  await b.click(words['undo']); await b.until('document.querySelectorAll(".moves button").length===2');
  await b.click(words['nav-beranda']); await b.until('document.querySelector(".home")'); console.log('lanjut:', (await text()).split('\n')[0]);
  await b.click(words['home-continue-go']); await b.until('document.querySelectorAll(".moves button").length===2');
  await b.click(words['resign']); await b.run('document.querySelector("dialog .main").click()'); await b.until(`document.body.innerText.includes(${JSON.stringify(words['lost'])})`);
  // A game with a clock: a move each, then the player's flag falls.
  await b.click(words['nav-main']); await b.until('document.querySelector(".levels")'); await b.run('document.querySelector("[name=tempo][value=\\"3+2\\"]").click()'); await b.shot(`${out}/3a-waktu.png`);
  await b.click(words['pick-start']); await b.until('document.querySelector(".clocks")'); await b.move('e2', 'e4', true); await b.until('document.querySelectorAll(".moves button").length===2');
  await b.move('d2', 'd4', false); await b.until('document.querySelectorAll(".moves button").length===4'); await b.wait(1500); await b.shot(`${out}/3b-jam.png`);
  const times = async () => (await b.run('return [...document.querySelectorAll("[role=timer]")].map(x=>x.textContent).join(" ")'));
  console.log('jam:', await times(), '| petunjuk ditawarkan:', (await text()).includes(words['hint-ask-1']));
  await b.click(words['nav-beranda']); await b.until('document.querySelector(".home")'); await b.click(words['home-continue-go']); await b.until('document.querySelector(".clocks")'); console.log('jam sesudah kembali:', await times());
  const post = (name, args) => b.run(`return JSON.stringify(await (await fetch("/api/${name}",{method:"POST",body:${JSON.stringify(JSON.stringify({ today: 20000, date: '2026-12-30', ...args }))}})).json())`);
  await b.click(words['nav-beranda']); await b.until('document.querySelector(".home")'); await b.wait(300);
  await post('keep', { level: 1, side: 0, tempo: '1+0', moves: ['e2e4', 'e7e5'], spent: [0, 0], used: 58000 });
  await b.click(words['nav-main']); await b.until(`document.body.innerText.includes(${JSON.stringify(words['over-time'])})`); await b.shot(`${out}/3c-habis.png`); console.log('waktu habis:', await times(), '| kalah:', (await text()).includes(words['lost']));
  const timed = 'e2e4 e7e5 g1f3 b8c6 f1c4 f8c5 e1g1 g8f6 d2d3 d7d6 c1g5 h7h6 g5h4 d8d7 b1c3 d7g4 h2h3 g4g6 f3h2 g6g2 g1g2 e8g8'.split(' ');
  await post('finish', { level: 4, side: 1, player: words.you, rival: words['level-4'], tempo: '5+0', moves: timed, spent: timed.map((_, i) => i === 19 ? 900 : i === 17 ? 160000 : 4000), resigned: true });
  await b.click(words['nav-ulasan']); await b.until('document.querySelector(".list")'); await b.run('document.querySelector(".list .open").click()'); await b.until('document.querySelector(".steps")', 60000);
  console.log('ulasan berjam:', (await text()).split('\n').slice(-8).join(' / ')); await b.click(words['review-whole']); await b.shot(`${out}/3d-ulasan.png`); console.log((await text()).includes(words['time-half'].split('{')[0]));
  await b.click(words['nav-ulasan']); await b.click(words['games-import']); await b.until('document.querySelector("textarea")');
  await b.run('document.querySelector("textarea").value="[White \\"Budi\\"]\\n[Black \\"Saya\\"]\\n[Date \\"2026.12.20\\"]\\n\\n1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 d6 6. Bg5 h6 7. Bh4 Qd7 8. Nc3 Qg4 9. h3 Qg6 10. Nh2 Qxg2+ 11. Kxg2 O-O 12. Nd5 Nxd5 13. exd5 1-0";document.querySelector("input[value=\\"1\\"]").checked=true');
  await b.shot(`${out}/4-ambil.png`); await b.click(words['import-go']);
  const t = Date.now(); await b.until('document.querySelector(".steps")', 60000); console.log('ulasan', Date.now() - t, 'ms'); await b.shot(`${out}/5-momen.png`);
  await b.click(words['show-answer']); await b.shot(`${out}/6-jawaban.png`); console.log(await text());
  await b.click(words['review-whole']); await b.shot(`${out}/7-seluruh.png`);
  await b.click(words['nav-latihan']); await b.until('document.querySelector(".board")'); await b.wait(900); await b.shot(`${out}/8-soal.png`);
  await b.click(words['show-answer']); await b.until(`document.body.innerText.includes(${JSON.stringify(words['puzzle-next'])})`);
  for (let i = 0; i < 4; i++) {
    await b.click(words['puzzle-next']); await b.wait(900);
    const id = await b.run('return document.querySelectorAll(".own").length'); if (!id) throw new Error('no moves offered');
    await b.click(words['show-answer']);
  }
  await b.shot(`${out}/9-jawab.png`);
  await b.click(words['nav-perkembangan']); await b.until('document.querySelector("table")'); await b.shot(`${out}/10-perkembangan.png`);
  await b.click(words['nav-pengaturan']); await b.until('document.querySelector(".form")'); await b.shot(`${out}/11-pengaturan.png`);
  // The other language, chosen by hand, and back to following the system.
  const choose = value => b.run(`const s=document.querySelector(".form select");s.value="${value}";s.dispatchEvent(new Event("change"))`);
  await choose(language === 'id' ? 'en' : 'id'); await b.until(`document.querySelector("h1")?.textContent===${JSON.stringify(other.text['nav-pengaturan'])}`);
  await b.click(other.text['nav-ulasan']); await b.until('document.querySelector(".games button, main li button, main button")'); await b.shot(`${out}/11b-bahasa-lain.png`);
  await b.click(other.text['nav-pengaturan']); await b.until('document.querySelector(".form select")'); await choose(''); await b.until(`document.querySelector("h1")?.textContent===${JSON.stringify(words['nav-pengaturan'])}`);
  await b.click(words['nav-beranda']); await b.shot(`${out}/12-beranda.png`);
  await b.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 800, deviceScaleFactor: 1, mobile: false }); await b.shot(`${out}/13-sempit.png`);
  console.log('lebar halaman', await b.run('return document.documentElement.scrollWidth'));
} catch (e) { console.log('GAGAL', e.message); await b.shot(`${out}/gagal.png`); }
console.log('kesalahan:', b.errors); await b.close(); process.exit();
