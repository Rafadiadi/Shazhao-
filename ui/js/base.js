// Small helpers shared by all screens.
const tauri = window.__TAURI__;

export function h(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
    else if (key in node && typeof value !== 'string') node[key] = value;
    else node.setAttribute(key, value === true ? '' : value);
  }
  node.append(...children.flat(9).filter(child => child !== null && child !== undefined && child !== false));
  return node;
}

/** Today as days since 1970 in the player's own time zone. */
const today = () => { const now = new Date(); return Math.floor((now.getTime() - now.getTimezoneOffset() * 60000) / 86400000); };
const date = () => { const now = new Date(); return [now.getFullYear(), now.getMonth() + 1, now.getDate()].map(x => String(x).padStart(2, '0')).join('-'); };

export async function call(name, args = {}, onprogress) {
  args = { today: today(), date: date(), ...args };
  if (tauri) {
    const channel = new tauri.core.Channel();
    channel.onmessage = value => onprogress?.(value);
    return tauri.core.invoke('call', { name, args, progress: channel });
  }
  const answer = await fetch(`/api/${name}`, { method: 'POST', body: JSON.stringify(args) });
  if (!answer.ok) throw await answer.text();
  return answer.json();
}

/** Commands of the window itself; absent when the page runs in a browser. */
export const desktop = tauri ? (name, args) => tauri.core.invoke(name, args) : null;

let timer;
export function notice(text) {
  const box = document.getElementById('notice');
  box.textContent = text;
  clearTimeout(timer);
  timer = setTimeout(() => { box.textContent = ''; }, 6000);
}

/** Runs an action and shows its error, if any. */
export async function attempt(work) {
  try { return await work(); } catch (error) { console.error(error); notice(typeof error === 'string' ? error : 'Ada yang gagal. Coba sekali lagi.'); }
}

export function confirmBox(title, text, yes) {
  return new Promise(resolve => {
    const box = h('dialog', { onclose: () => { resolve(box.returnValue === 'yes'); box.remove(); } },
      h('form', { method: 'dialog' }, h('h2', {}, title), h('p', {}, text),
        h('div', { class: 'row' }, h('button', { class: 'button', value: 'no' }, 'Batal'), h('button', { class: 'button main', value: 'yes' }, yes))));
    document.body.append(box);
    box.showModal();
  });
}

export const settings = { name: '', sound: true, coordinates: true, showMoves: true, saveGames: true };

let audio;
/** A short wooden tap; captures sound a little heavier. */
export function tap(heavy = false) {
  if (!settings.sound) return;
  try {
    audio ??= new AudioContext();
    const length = heavy ? .09 : .055, buffer = audio.createBuffer(1, audio.sampleRate * length, audio.sampleRate), data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = (Math.random() * 2 - 1) * Math.exp(-i / data.length * 7);
    const source = audio.createBufferSource(), filter = audio.createBiquadFilter(), gain = audio.createGain();
    source.buffer = buffer; filter.type = 'bandpass'; filter.frequency.value = heavy ? 480 : 900; filter.Q.value = 1.4; gain.gain.value = heavy ? 1.1 : .8;
    source.connect(filter).connect(gain).connect(audio.destination);
    source.start();
  } catch { /* no sound device */ }
}

export const themes = {
  'skakmat-terlewat': 'Skakmat terlewat', 'kena-skakmat': 'Kena skakmat', 'bidak-gratis': 'Bidak tidak dijaga', garpu: 'Garpu', taktik: 'Taktik beberapa langkah',
  'untung-terlewat': 'Bidak lawan yang bisa diambil', posisi: 'Posisi dan akhir partai',
};
export const puzzleThemes = {
  mateIn1: 'Skakmat 1 langkah', mateIn2: 'Skakmat 2 langkah', mateIn3: 'Skakmat 3 langkah', hangingPiece: 'Bidak tidak dijaga', fork: 'Garpu', pin: 'Ikatan (pin)', skewer: 'Tusukan (skewer)', discoveredAttack: 'Serangan terbuka',
  deflection: 'Mengalihkan penjaga', trappedPiece: 'Bidak terjebak', backRankMate: 'Skakmat baris belakang', promotion: 'Promosi pion', defensiveMove: 'Bertahan', attraction: 'Memancing bidak', endgame: 'Akhir partai',
};
