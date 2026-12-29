import { h, call } from './base.js';
import { Board } from './board.js';
import { go } from './app.js';

export async function home() {
  const d = await call('home');
  const first = !d.games && !d.solvedToday && !d.current;
  const [title, text, label, act] = {
    continue: [`Partaimu melawan ${d.level} belum selesai.`, 'Papannya masih seperti saat kamu tinggalkan.', 'Lanjutkan partai', () => go('main')],
    review: ['Partai terakhirmu belum diulas.', 'Lihat momen yang paling menentukan, lalu cari sendiri langkah yang lebih baik.', 'Ulas partai', () => go('ulasan', { id: d.game })],
    cards: [d.due === 1 ? 'Ada satu posisi yang perlu kamu ulang hari ini.' : `Ada ${d.due} posisi yang perlu kamu ulang hari ini.`, 'Ini dari partaimu sendiri. Dulu kamu salah di sini. Sekarang bagaimana?', 'Mulai latihan', () => go('latihan')],
    puzzles: ['Waktunya mengasah mata.', `Sepuluh soal sehari sudah cukup. Hari ini kamu sudah mengerjakan ${d.solvedToday}.`, 'Kerjakan soal', () => go('latihan', { tab: 'soal' })],
    play: first ? ['Mulai dengan satu partai.', 'Dari partaimu, Shāzhāo tahu apa yang perlu kamu latih. Kalah pun berguna.', 'Pilih lawan', () => go('main')] : ['Latihan hari ini selesai.', 'Sekarang coba dalam partai sungguhan.', 'Pilih lawan', () => go('main')],
  }[d.next];
  const board = new Board({ side: d.side });
  board.show(d.fen, { quiet: true });
  board.node.setAttribute('inert', '');
  const facts = [[d.playedToday, 'partai hari ini'], [d.solvedToday, 'soal hari ini'], [d.due, 'posisi perlu diulang'], [d.waiting, 'posisi menunggu gilirannya']].filter(x => x[0] > 0);
  return { node: h('div', { class: 'home' },
    h('div', { class: 'words' },
      h('h1', {}, title), h('p', { class: 'lead' }, text),
      h('button', { class: 'button main big', type: 'button', onclick: act }, label),
      first && h('button', { class: 'link', type: 'button', onclick: () => go('ulasan', { import: true }) }, 'Atau ulas partai yang sudah kamu mainkan di tempat lain'),
      facts.length > 0 && h('dl', {}, facts.map(([n, word]) => [h('dt', {}, String(n)), h('dd', {}, word)]))),
    board.node) };
}
