import { h, call, attempt, puzzleThemes, themes } from './base.js';
import { Board } from './board.js';
import { go } from './app.js';

export async function practice(options) {
  const cards = await call('card');
  const tab = options.tab ?? (options.theme || !cards.left ? 'soal' : 'ulang');
  let alive = true;
  const body = h('div', {});
  const tabs = h('div', { class: 'steps', style: 'margin-bottom:1.2rem' },
    h('button', { type: 'button', 'aria-current': tab === 'ulang' ? 'page' : undefined, onclick: () => go('latihan', { tab: 'ulang' }) }, `Kesalahanmu (${cards.left})`),
    h('button', { type: 'button', 'aria-current': tab === 'soal' ? 'page' : undefined, onclick: () => go('latihan', { tab: 'soal' }) }, 'Soal'));
  const live = () => alive;
  if (tab === 'ulang') await repeat(body, cards, live); else await puzzles(body, options.theme ?? '', live);
  return { node: [tabs, body], stop: () => { alive = false; } };
}

const days = n => n === 1 ? 'besok' : `${n} hari lagi`;

async function repeat(body, d, live) {
  if (!d.card) {
    body.replaceChildren(h('h1', {}, d.total ? 'Tidak ada yang perlu diulang sekarang.' : 'Belum ada kesalahan untuk dilatih.'),
      h('p', { style: 'margin:.6rem 0 1.2rem;max-width:60ch' }, d.total ? `Posisi berikutnya muncul ${days(d.nextIn)}. Jeda itu sengaja: mengulang tepat sebelum lupa membuatnya melekat.` : 'Mainkan dan ulas satu partai. Momen pentingnya akan muncul di sini keesokan harinya.'),
      h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => go(d.total ? 'latihan' : 'main', { tab: 'soal' }) }, d.total ? 'Kerjakan soal' : 'Main satu partai')));
    return;
  }
  const { card } = d, side = card.board.turn;
  const board = new Board({ side, onmove: answer }), panel = h('div', { class: 'side' });
  let failed = false;
  const ask = (text, bad) => panel.replaceChildren(h('h2', {}, side ? 'Hitam jalan' : 'Putih jalan'), h('p', { class: 'soft' }, `Dari partaimu melawan ${card.rival}, ${card.date}.`), h('div', { class: bad ? 'answer bad' : '', role: 'status' }, h('p', {}, text)), h('div', { class: 'row' }, h('button', { class: 'button', onclick: () => answer('') }, 'Tunjukkan jawabannya')));
  const start = () => board.show(card.fen, { legal: card.board.legal, check: card.board.check, quiet: true });
  const more = async () => { const next = await call('card'); if (live()) await repeat(body, next, live); };

  function answer(move) {
    attempt(async () => {
      if (move) ask('Sebentar, langkahmu sedang diperiksa…');
      const r = await call('answer_card', { id: card.id, answer: move, failed });
      if (!live()) return;
      if (!r.verdict.correct && move) { failed = true; start(); return ask(`Belum. ${r.verdict.text} Coba lagi.`, true); }
      board.onmove = null;
      board.show(r.after.fen, { last: move || null, marks: move ? [] : [r.verdict.best.slice(0, 2), r.verdict.best.slice(2, 4)] });
      if (move) board.seal();
      panel.replaceChildren(h('div', { class: move ? 'answer good' : 'answer', role: 'status' }, h('h2', {}, move ? 'Ketemu' : `Jawabannya ${r.verdict.best_san}`), h('p', {}, r.verdict.text)),
        h('p', {}, `Di partai kamu memainkan ${card.played}. ${r.why.text}`),
        h('p', { class: 'soft' }, r.learned ? 'Posisi ini sudah kamu kuasai dan tidak akan muncul lagi.' : `Muncul lagi ${days(r.back)}.`),
        h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => attempt(more) }, 'Lanjut')));
      panel.querySelector('.button').focus();
    });
  }
  start(); ask('Di sini kamu pernah salah. Apa langkah yang lebih baik?');
  body.replaceChildren(h('div', { class: 'table' }, h('div', {}, board.node), panel));
}

async function puzzles(body, theme, live) {
  const board = new Board({}), panel = h('div', { class: 'side' });
  let d, step, failed, busy;
  const picker = h('select', { 'aria-label': 'Jenis soal', class: 'button', onchange: () => { theme = picker.value; attempt(load); } },
    h('option', { value: '' }, 'Campuran'), Object.entries(puzzleThemes).map(([key, label]) => h('option', { value: key, selected: key === theme }, label)));
  if (theme.includes(',')) picker.append(h('option', { value: theme, selected: true }, 'Yang perlu kamu latih'));

  const rating = value => h('p', { class: 'soft' }, `Tingkat soalmu ${value}. Soal ke-${d.todayCount + 1} hari ini.`);
  const ask = (title, text, kind) => panel.replaceChildren(h('h2', {}, title), h('div', { class: kind ? `answer ${kind}` : '', role: 'status' }, h('p', {}, text)), h('div', { class: 'row' }, h('button', { class: 'button', onclick: () => answer('') }, 'Tunjukkan jawabannya'), picker), rating(d.rating));

  async function load() {
    d = await call('puzzle', { theme });
    if (!live()) return;
    step = 1; failed = false; busy = false;
    board.turnTo(d.side);
    board.onmove = null;
    board.show(d.before, { quiet: true });
    ask(d.side ? 'Hitam jalan' : 'Putih jalan', d.because ? `Cari langkah terbaik. Soal ini dipilih karena partaimu: ${themes[d.because].toLowerCase()}.` : 'Cari langkah terbaik.');
    const mine = d;
    setTimeout(() => { if (live() && d === mine) turn(d.board, d.setup); }, 500);
  }
  function turn(state, last) { board.onmove = answer; board.show(state.fen, { legal: state.legal, last, check: state.check }); d.board = state; d.last = last; }

  function answer(move) {
    if (busy || !board.onmove) return;
    busy = true;
    attempt(async () => {
      const mine = d, r = await call('answer_puzzle', { id: d.id, step, answer: move, failed });
      if (!live() || d !== mine) return;
      if (r.rating) { d.rating = r.rating; d.change = r.change; }
      if (!r.correct && move) {
        failed = true;
        turn(d.board, d.last);
        return ask('Belum tepat', `${r.text ?? ''} Coba lagi.`, 'bad');
      }
      if (!move) {
        failed = true; board.onmove = null;
        board.show(d.board.fen, { marks: [r.best.slice(0, 2), r.best.slice(2, 4)], quiet: true });
        return end(`Jawabannya ${r.bestSan}`, 'Perhatikan langkah itu, lalu coba soal berikutnya.', false, r.theme);
      }
      board.onmove = null;
      board.show(r.after.fen, { last: move });
      if (r.finished) { board.seal(); return end('Ketemu', failed ? 'Akhirnya kena juga.' : 'Kamu melihatnya sampai selesai.', true, r.theme); }
      step += 2;
      ask('Benar, lanjutkan', 'Lawan menjawab. Apa langkah berikutnya?', 'good');
      setTimeout(() => { if (live() && d === mine) turn(r.board, r.reply); }, 450);
    }).finally(() => { busy = false; });
  }
  function end(title, text, good, kind) {
    const next = h('button', { class: 'button main', onclick: () => attempt(load) }, 'Soal berikutnya');
    panel.replaceChildren(h('div', { class: `answer${good ? ' good' : ''}`, role: 'status' }, h('h2', {}, title), h('p', {}, text), h('p', { class: 'soft' }, `Tema: ${puzzleThemes[kind]}.`)), h('div', { class: 'row' }, next, picker),
      h('p', { class: 'soft' }, `Tingkat soalmu ${d.rating}${d.change ? ` (${d.change > 0 ? '+' : '−'}${Math.abs(d.change)})` : ''}.`));
    next.focus();
  }
  body.replaceChildren(h('div', { class: 'table' }, h('div', {}, board.node), panel));
  await load();
}
