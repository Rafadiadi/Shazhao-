import { h, call, attempt, confirmBox } from './base.js';
import { Board, moveList } from './board.js';
import { go } from './app.js';

export async function games(options) {
  if (options.id) return review(options.id);
  if (options.import) return importer();
  const list = await call('games');
  return { node: h('div', {},
    h('h1', {}, 'Ulasan partai'),
    h('p', { style: 'margin-top:.6rem;max-width:60ch' }, list.length ? 'Pilih partai untuk melihat momen yang paling menentukan.' : 'Belum ada partai. Mainkan satu di sini, atau bawa partai dari Chess.com, Lichess, atau Crescendo.'),
    h('div', { class: 'row', style: 'margin-top:1rem' }, h('button', { class: 'button main', onclick: () => go('ulasan', { import: true }) }, 'Ambil partai dari tempat lain')),
    list.length > 0 && h('ul', { class: 'list' }, list.map(g => {
      const won = g.result === ['1-0', '0-1'][g.side], drawn = g.result === '1/2-1/2';
      return h('li', {},
        h('div', {}, h('button', { class: 'open', onclick: () => go('ulasan', { id: g.id }) }, `${g.white} – ${g.black}`), h('div', { class: 'soft' }, `${g.date}, ${Math.ceil(g.moves / 2)} langkah`)),
        h('span', {}, g.result === '*' ? 'Tanpa hasil' : won ? 'Menang' : drawn ? 'Remis' : 'Kalah'),
        h('span', { class: 'soft' }, g.reviewed ? g.accuracy ? `Akurasi ${Math.round(g.accuracy)}%` : 'Sudah diulas' : 'Belum diulas'),
        h('button', { class: 'link', 'aria-label': `Hapus partai ${g.white} lawan ${g.black}`, onclick: async () => { if (await confirmBox('Hapus partai ini?', 'Ulasan dan latihan yang berasal dari partai ini ikut terhapus.', 'Hapus')) { await attempt(() => call('delete_game', { id: g.id })); go('ulasan'); } } }, 'Hapus'));
    }))) };
}

function importer() {
  const text = h('textarea', { name: 'pgn', required: true, placeholder: '1. e4 e5 2. Nf3 Nc6 …', spellcheck: 'false' });
  const form = h('form', { class: 'form', style: 'margin-top:1.2rem', onsubmit: e => {
    e.preventDefault();
    attempt(async () => { const { id } = await call('import', { pgn: text.value, side: +new FormData(form).get('side') }); go('ulasan', { id }); });
  } },
    h('label', { class: 'field' }, 'Teks partai (PGN)', text),
    h('label', { class: 'field' }, 'Atau pilih berkas .pgn', h('input', { type: 'file', accept: '.pgn,.txt', onchange: async e => { const file = e.target.files[0]; if (file) text.value = await file.text(); } })),
    h('fieldset', {}, h('legend', {}, 'Kamu bermain sebagai'), h('div', { class: 'row' }, h('label', {}, h('input', { type: 'radio', name: 'side', value: '0', checked: true }), 'Putih'), h('label', {}, h('input', { type: 'radio', name: 'side', value: '1' }), 'Hitam'))),
    h('div', { class: 'row' }, h('button', { class: 'button main' }, 'Ulas partai'), h('button', { class: 'button', type: 'button', onclick: () => go('ulasan') }, 'Batal')));
  return { node: h('div', {}, h('h1', {}, 'Ambil partai'), h('p', { style: 'margin-top:.6rem;max-width:60ch' }, 'Di Chess.com dan Lichess, buka partaimu, pilih Bagikan atau Share, lalu salin PGN-nya.'), form) };
}

async function review(id) {
  let alive = true, d;
  const bar = h('progress', { max: 1, value: 0, 'aria-label': 'Kemajuan ulasan' });
  const page = h('div', {}, h('h1', {}, 'Membaca partaimu'), h('p', { style: 'margin:.6rem 0 1rem' }, 'Setiap posisi diperiksa. Biasanya selesai dalam beberapa detik.'), h('div', { style: 'max-width:28rem' }, bar));
  attempt(async () => {
    try { d = await call('review', { id }, x => { bar.value = x; }); } catch (error) { if (alive) go('ulasan'); throw error; }
    if (alive) open();
  });

  function open() {
    const { game, sans, fens, review: r } = d, side = game.side, board = new Board({ side });
    const panel = h('div', { class: 'side' }), slips = r.moments.map(m => m.ply), done = new Set();
    const good = r.good, stops = [...r.moments.map((m, i) => ({ label: r.moments.length > 1 ? `Momen ${i + 1}` : 'Momen penting', m })), ...(good ? [{ label: 'Langkah bagusmu', good }] : []), { label: 'Seluruh partai' }];
    let at = 0;
    const tabs = () => h('div', { class: 'steps' }, stops.map((s, i) => h('button', { type: 'button', 'aria-current': i === at ? 'step' : undefined, onclick: () => { at = i; show(); } }, s.label)));
    const next = () => at < stops.length - 1 && h('button', { class: 'button main', onclick: () => { at++; show(); } }, 'Lanjut');
    const where = ply => `Langkah ${Math.floor(ply / 2) + 1}`;

    function show() {
      const stop = stops[at];
      board.onmove = null;
      if (stop.good) {
        attempt(async () => {
          board.show(fens[good.ply + 1], { last: good.played, quiet: true }); board.seal();
          fill(h('h2', {}, `${where(good.ply)}: ${good.san}`), h('p', {}, good.text), h('p', { class: 'soft' }, 'Ini langkah terbaik, dan langkah lain jauh lebih lemah. Kamu menemukannya sendiri.'), h('div', { class: 'row' }, next()));
        });
      } else if (stop.m) moment(stop.m); else whole(fens.length - 1);
    }
    const fill = (...nodes) => panel.replaceChildren(...[tabs(), ...nodes].filter(Boolean));

    async function moment(m) {
      const position = await call('position', { start: m.fen, moves: [] });
      const start = () => {
        board.onmove = move => answer(move);
        board.show(m.fen, { legal: position.legal, last: m.ply ? moveOf(m.ply - 1) : null, check: position.check, quiet: true });
      };
      const reveal = () => {
        done.add(m); board.onmove = null;
        board.show(m.fen, { marks: [m.best.slice(0, 2), m.best.slice(2, 4)], quiet: true });
        fill(h('h2', {}, m.why.title), h('p', {}, `Kamu memainkan ${m.played_san}. ${m.why.text}`), h('div', { class: 'answer' }, h('h3', {}, `Lebih baik: ${m.best_san}`), h('p', {}, m.why.better)), h('p', { class: 'soft' }, 'Posisi ini akan muncul lagi di Latihan mulai besok.'), h('div', { class: 'row' }, next()));
      };
      const ask = text => fill(h('h2', {}, `${where(m.ply)}: kamu memainkan ${m.played_san}`), h('p', {}, text), h('div', { class: 'row' }, h('button', { class: 'button', onclick: reveal }, 'Tunjukkan jawabannya')));
      const answer = move => attempt(async () => {
        ask('Sebentar, langkahmu sedang diperiksa…');
        if (move === m.played) { start(); return ask('Itu langkah yang kamu mainkan di partai. Cari yang lain.'); }
        const { verdict, after } = await call('try', { start: m.fen, answer: move });
        if (!alive || stops[at].m !== m) return;
        if (!verdict.correct) { start(); return ask(`Belum. ${verdict.text} Coba lagi.`); }
        done.add(m);
        board.onmove = null; board.show(after.fen, { last: move }); board.seal();
        fill(h('h2', {}, 'Ketemu'), h('p', {}, verdict.text), h('p', {}, `Di partai kamu memainkan ${m.played_san}. ${m.why.text}`), h('div', { class: 'row' }, next()));
      });
      if (stops[at].m !== m) return;
      if (done.has(m)) return reveal();
      start();
      ask('Ada langkah yang jauh lebih baik di sini. Cari dan mainkan di papan.');
    }

    const moveOf = ply => game.moves[ply];

    function whole(ply) {
      board.onmove = null;
      const jump = n => whole(Math.max(0, Math.min(fens.length - 1, n)));
      board.show(fens[ply], { last: ply ? moveOf(ply - 1) : null, quiet: true });
      const [mine, theirs] = [r.accuracy[side], r.accuracy[1 - side]];
      fill(
        h('p', {}, mine ? `Akurasimu ${Math.round(mine)}%, lawan ${Math.round(theirs)}%.` : 'Partai ini terlalu pendek untuk dihitung akurasinya.', !r.moments.length && ' Tidak ada kesalahan besar di pihakmu.'),
        graph(r.chances, side, ply, jump), moveList(sans, ply, jump, slips),
        h('div', { class: 'row' }, h('button', { class: 'button', disabled: ply === 0, onclick: () => jump(ply - 1) }, 'Mundur'), h('button', { class: 'button', disabled: ply === fens.length - 1, onclick: () => jump(ply + 1) }, 'Maju')),
        h('p', { class: 'soft' }, 'Garis menunjukkan peluang menangmu. Langkah bergaris bawah adalah momen penting.'));
    }

    page.replaceChildren(h('div', { class: 'table' }, h('div', {}, board.node), panel));
    show();
  }
  return { node: page, stop: () => { alive = false; } };
}

/** Winning chances of the player over the game; a click jumps to that move. */
function graph(chances, side, ply, jump) {
  const w = 400, tall = 110, x = i => i / Math.max(1, chances.length - 1) * w, y = v => tall - (side ? 100 - v : v) / 100 * (tall - 8) - 4;
  const line = chances.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('');
  const box = h('div', { onclick: e => { const r = box.getBoundingClientRect(); jump(Math.round((e.clientX - r.left) / r.width * (chances.length - 1))); } });
  box.innerHTML = `<svg class="graph" viewBox="0 0 ${w} ${tall}" role="img" aria-label="Peluang menangmu sepanjang partai"><path d="${line}L${w} ${tall}L0 ${tall}Z" fill="#9db8aa"/><path d="M0 ${tall / 2}H${w}" stroke="#46564f" stroke-dasharray="3 4"/><path d="${line}" fill="none" stroke="#1f4a3f" stroke-width="2"/><path d="M${x(ply)} 0V${tall}" stroke="#17211e" stroke-width="1.5"/></svg>`;
  return box;
}
