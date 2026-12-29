// Drives a headless Chrome over its debugging port, to try the page and take pictures.
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
export async function open(url, profile, { language = 'id', port = 9333, width = 1360, height = 860 } = {}) {
  const chrome = spawn('C:/Program Files/Google/Chrome/Application/chrome.exe', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--no-first-run', `--window-size=${width},${height}`, 'about:blank'], { stdio: 'ignore' });
  let target;
  for (let i = 0; i < 50 && !target; i++) { await new Promise(r => setTimeout(r, 200)); target = (await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).catch(() => [])).find(t => t.type === 'page'); }
  const socket = new WebSocket(target.webSocketDebuggerUrl); await new Promise(r => socket.onopen = r);
  let id = 0; const waiting = new Map(), errors = [];
  socket.onmessage = e => { const m = JSON.parse(e.data); if (m.id) waiting.get(m.id)(m); else if (m.method === 'Network.loadingFailed') errors.push('network: ' + m.params.errorText); else if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text); else if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map(a => a.value ?? a.description).join(' ')); };
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); socket.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable'); await send('Network.enable'); await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 Chrome', acceptLanguage: language });
  await send('Page.navigate', { url });
  const wait = ms => new Promise(r => setTimeout(r, ms));
  const run = async code => { const m = await send('Runtime.evaluate', { expression: `(async()=>{${code}})()`, awaitPromise: true, returnByValue: true }); if (m.result.exceptionDetails) throw new Error(m.result.exceptionDetails.exception?.description); return m.result.result.value; };
  const until = async (code, ms = 20000) => { const end = Date.now() + ms; while (!await run(`return !!(${code})`)) { if (Date.now() > end) throw new Error('waited for ' + code + '\n' + await run('return document.body.innerText')); await wait(60); } };
  const click = async text => { await until(`[...document.querySelectorAll('button')].some(b=>b.textContent.includes(${JSON.stringify(text)})&&!b.disabled)`); await run(`[...document.querySelectorAll('button')].find(b=>b.textContent.includes(${JSON.stringify(text)})&&!b.disabled).click()`); await wait(250); };
  // A real mouse, so that hit testing and dragging are tried as well.
  const square = async name => JSON.parse(await run(`const r=document.querySelector('[data-square=${name}]').getBoundingClientRect();return JSON.stringify([r.x+r.width/2,r.y+r.height/2])`));
  const mouse = (type, [x, y]) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 });
  const move = async (from, to, drag) => { const a = await square(from), b = await square(to); await mouse('mousePressed', a); if (drag) { await mouse('mouseMoved', [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]); await mouse('mouseMoved', b); await mouse('mouseReleased', b); } else { await mouse('mouseReleased', a); await mouse('mousePressed', b); await mouse('mouseReleased', b); } };
  const shot = async file => { await wait(350); const m = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(file, Buffer.from(m.result.data, 'base64')); };
  return { send, run, until, click, move, shot, wait, errors, close: async () => { await send('Browser.close'); chrome.kill(); } };
}
