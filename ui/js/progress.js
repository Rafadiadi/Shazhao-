import { h, call, themes } from './base.js';
import { go } from './app.js';

export async function progress() {
  const d = await call('progress');
  if (!d.recentGames && !d.ratings.length) return { node: h('div', {}, h('h1', {}, 'Belum ada yang bisa ditunjukkan.'), h('p', { style: 'margin:.6rem 0 1.2rem;max-width:60ch' }, 'Setelah satu partai diulas atau beberapa soal dikerjakan, di sini terlihat apa yang membaik dan apa yang masih lemah.'), h('button', { class: 'button main', onclick: () => go('main') }, 'Main satu partai')) };
  const worst = [...d.skills].filter(s => s.recent > 1 && s.theme !== 'posisi').sort((a, b) => b.recent - a.recent)[0];
  const change = s => !d.beforeGames ? '' : perGame(s.recent, d.recentGames) < perGame(s.before, d.beforeGames) - .05 ? 'membaik' : perGame(s.recent, d.recentGames) > perGame(s.before, d.beforeGames) + .05 ? 'lebih sering' : 'tetap';
  return { node: h('div', {},
    h('h1', {}, worst ? `Paling sering: ${themes[worst.theme].toLowerCase()}.` : d.recentGames < 3 ? 'Baru sedikit partai untuk dinilai.' : 'Tidak ada kelemahan yang menonjol.'),
    worst && h('p', { style: 'margin:.6rem 0 0' }, `${worst.recent} kali dalam ${d.recentGames} partai terakhir. `, h('button', { class: 'link', onclick: () => go('latihan', { theme: worst.puzzles }) }, 'Latih ini sekarang')),
    h('section', { style: 'margin-top:2rem' }, h('h2', {}, 'Kesalahan menurut jenisnya'),
      h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Jenis'), h('th', { class: 'num' }, d.recentGames > 1 ? `${d.recentGames} partai terakhir` : 'Partai terakhir'), h('th', {}, d.beforeGames ? 'Dibanding sebelumnya' : ''), h('th', { class: 'num' }, 'Soal benar'), h('th', {}))),
        h('tbody', {}, d.skills.map(s => h('tr', {}, h('td', {}, themes[s.theme]), h('td', { class: 'num' }, String(s.recent)), h('td', {}, change(s)), h('td', { class: 'num' }, s.tries ? `${s.correct} dari ${s.tries}` : '–'), h('td', { class: 'num' }, h('button', { class: 'link', 'aria-label': `Latih ${themes[s.theme]}`, onclick: () => go('latihan', { theme: s.puzzles }) }, 'Latih'))))))),
    d.ratings.length > 1 && h('section', {}, h('h2', {}, `Tingkat soal: ${d.rating}`), line(d.ratings, 'Tingkat soal dari waktu ke waktu')),
    d.accuracy.length > 1 && h('section', {}, h('h2', {}, `Akurasi partai: ${Math.round(d.accuracy.at(-1).value)}% di partai terakhir`), line(d.accuracy.map(x => x.value), 'Akurasi setiap partai', 0, 100)),
    h('section', {}, h('h2', {}, `Berlatih ${d.days.filter(Boolean).length} dari 28 hari terakhir`),
      h('div', { class: 'days', role: 'img', 'aria-label': 'Jumlah partai dan soal per hari' }, d.days.map((n, i) => h('div', { class: n ? 'on' : undefined, style: `height:${n ? 20 + 80 * n / Math.max(...d.days) : 5}%`, title: `${i === 27 ? 'Hari ini' : `${27 - i} hari lalu`}: ${n} partai dan soal` })))),
    (d.learned > 0 || d.cards > 0) && h('p', { style: 'margin-top:1.6rem' }, `${d.learned} posisi sudah kamu kuasai, ${d.cards} masih dilatih.`)) };
}
const perGame = (n, games) => n / Math.max(1, games);

function line(values, label, low = Math.min(...values) - 30, high = Math.max(...values) + 30) {
  const w = 800, tall = 150, x = i => 45 + i / (values.length - 1) * (w - 55), y = v => tall - 10 - (v - low) / (high - low) * (tall - 20);
  const box = h('div', { style: 'max-width:60rem' });
  box.innerHTML = `<svg viewBox="0 0 ${w} ${tall}" role="img" aria-label="${label}" style="width:100%;height:auto;display:block"><g fill="#46564f" font-size="13" font-family="Alegreya Sans">${[low, (low + high) / 2, high].map(v => `<text x="0" y="${y(v) + 4}">${Math.round(v)}</text><path d="M42 ${y(v)}H${w}" stroke="#a9bbb0"/>`).join('')}</g><path d="${values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('')}" fill="none" stroke="#1f4a3f" stroke-width="2.5" stroke-linejoin="round"/></svg>`;
  return box;
}
