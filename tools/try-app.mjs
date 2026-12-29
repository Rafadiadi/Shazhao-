// Tries the real window with its own data, beside an installed copy:
//   TAURI_CONFIG='{"identifier":"com.rafadiadi.shazhao.test"}' cargo build -p shazhao --features inspect,tauri/custom-protocol --target-dir target/check
//   node tools/try-app.mjs <folder for pictures>
const program = 'target/check/debug/shazhao.exe';
import { spawn } from 'node:child_process'; import { writeFileSync } from 'node:fs';
const app = spawn(program, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9334' }, stdio: ['ignore', 'inherit', 'inherit'] });
const t0 = Date.now(); let target;
for (let i = 0; i < 60 && !target; i++) { await new Promise(r => setTimeout(r, 200)); target = (await fetch('http://127.0.0.1:9334/json').then(r => r.json()).catch(() => [])).find(t => t.type === 'page'); }
const ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
let id = 0; const w = new Map(), errors = []; ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) w.get(m.id)(m); else if (/exceptionThrown|entryAdded/.test(m.method)) errors.push(JSON.stringify(m.params).slice(0, 400)); };
const send = (method, params = {}) => new Promise(r => { w.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
await send('Runtime.enable'); await send('Log.enable');
const run = async c => { const m = await send('Runtime.evaluate', { expression: `(async()=>{${c}})()`, awaitPromise: true, returnByValue: true }); return m.result.exceptionDetails ? 'ERR ' + JSON.stringify(m.result.exceptionDetails.exception) : m.result.result.value; };
const until = async (c, ms = 30000) => { const end = Date.now() + ms; while (!await run(`return !!(${c})`)) { if (Date.now() > end) throw Error(c); await new Promise(r => setTimeout(r, 80)); } };
const click = async t => { await until(`[...document.querySelectorAll('button')].some(b=>b.textContent.includes('${t}'))`); await run(`[...document.querySelectorAll('button')].find(b=>b.textContent.includes('${t}')).click()`); await new Promise(r => setTimeout(r, 400)); };
const shot = async n => writeFileSync(`${process.argv[2]}/${n}.png`, Buffer.from((await send('Page.captureScreenshot')).result.data, 'base64'));
try {
  await until('document.querySelector("h1")'); console.log('siap dalam', Date.now() - t0, 'ms;', await run('return document.querySelector("h1").innerText+" | font "+document.fonts.check("16px Alegreya Sans")'));
  const { text: words } = await import(`../ui/lang/${await run('return document.documentElement.lang')}.js`); console.log('bahasa:', await run('return navigator.language+" "+document.documentElement.lang'));
  await click(words['home-import']); await run('document.querySelector("textarea").value="1. e4 e5 2. Nf3 Nc6 3. Bc4 Nd4 4. Nxe5 Qg5 5. Nxf7 Qxg2 6. Rf1 Qxe4+ 7. Be2 Nf3# 0-1"'); await click(words['import-go']);
  await until('document.querySelector(".steps")'); await shot('real-momen'); console.log(await run('return document.querySelector(".side").innerText')); await click(words['show-answer']); console.log(await run('return document.querySelector(".side").innerText'));
  await shot('real-jawaban'); await click(words['nav-pengaturan']); await until('document.querySelector(".form")'); console.log(await run('return document.querySelectorAll(".form")[1].innerText'));
  await click(words['set-check']); await new Promise(r => setTimeout(r, 4000)); console.log('pembaruan:', await run('return document.getElementById("notice").innerText'));
  const second = spawn(program); const code = await Promise.race([new Promise(r => second.on('exit', r)), new Promise(r => setTimeout(() => { second.kill(); r('masih jalan'); }, 4000))]); console.log('jendela kedua keluar:', code);
} catch (e) { console.log('GAGAL', e.message); await shot('real-gagal'); }
console.log('kesalahan:', errors); app.kill(); process.exit();
