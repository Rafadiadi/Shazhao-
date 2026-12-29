import { t } from './text.js';
import { h, call } from './base.js';
import { go } from './app.js';

export async function progress() {
  const d = await call('progress');
  if (!d.recentGames && !d.ratings.length) return { node: h('div', {}, h('h1', {}, t('progress-none')), h('p', { style: 'margin:.6rem 0 1.2rem;max-width:60ch' }, t('progress-none-text')), h('button', { class: 'button main', onclick: () => go('main') }, t('play-one'))) };
  const worst = [...d.skills].filter(s => s.recent > 1 && s.theme !== 'posisi').sort((a, b) => b.recent - a.recent)[0];
  const change = s => !d.beforeGames ? '' : perGame(s.recent, d.recentGames) < perGame(s.before, d.beforeGames) - .05 ? t('better') : perGame(s.recent, d.recentGames) > perGame(s.before, d.beforeGames) + .05 ? t('worse') : t('same');
  return { node: h('div', {},
    h('h1', {}, worst ? t('progress-worst', t(worst.theme).toLowerCase()) : d.recentGames < 3 ? t('progress-few') : t('progress-fine')),
    worst && h('p', { style: 'margin:.6rem 0 0' }, t('progress-times', worst.recent, d.recentGames), h('button', { class: 'link', onclick: () => go('latihan', { theme: worst.puzzles }) }, t('progress-train'))),
    h('section', { style: 'margin-top:2rem' }, h('h2', {}, t('progress-kinds')),
      h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, t('progress-kind')), h('th', { class: 'num' }, t('progress-recent', d.recentGames)), h('th', {}, d.beforeGames ? t('progress-compared') : ''), h('th', { class: 'num' }, t('progress-right')), h('th', {}))),
        h('tbody', {}, d.skills.map(s => h('tr', {}, h('td', {}, t(s.theme)), h('td', { class: 'num' }, String(s.recent)), h('td', {}, change(s)), h('td', { class: 'num' }, s.tries ? t('progress-of', s.correct, s.tries) : '–'), h('td', { class: 'num' }, h('button', { class: 'link', 'aria-label': t('train-label', t(s.theme)), onclick: () => go('latihan', { theme: s.puzzles }) }, t('train')))))))),
    d.ratings.length > 1 && h('section', {}, h('h2', {}, t('progress-rating', d.rating)), line(d.ratings, t('progress-rating-label'))),
    d.accuracy.length > 1 && h('section', {}, h('h2', {}, t('progress-accuracy', Math.round(d.accuracy.at(-1).value))), line(d.accuracy.map(x => x.value), t('progress-accuracy-label'), 0, 100)),
    h('section', {}, h('h2', {}, t('progress-days', d.days.filter(Boolean).length)),
      h('div', { class: 'days', role: 'img', 'aria-label': t('progress-days-label') }, d.days.map((n, i) => h('div', { class: n ? 'on' : undefined, style: `height:${n ? 20 + 80 * n / Math.max(...d.days) : 5}%`, title: t('progress-day', 27 - i, n) })))),
    (d.learned > 0 || d.cards > 0) && h('p', { style: 'margin-top:1.6rem' }, t('progress-learned', d.learned, d.cards))) };
}
const perGame = (n, games) => n / Math.max(1, games);

function line(values, label, low = Math.min(...values) - 30, high = Math.max(...values) + 30) {
  const w = 800, tall = 150, x = i => 45 + i / (values.length - 1) * (w - 55), y = v => tall - 10 - (v - low) / (high - low) * (tall - 20);
  const box = h('div', { style: 'max-width:60rem' });
  box.innerHTML = `<svg viewBox="0 0 ${w} ${tall}" role="img" aria-label="${label}" style="width:100%;height:auto;display:block"><g fill="#46564f" font-size="13" font-family="Alegreya Sans">${[low, (low + high) / 2, high].map(v => `<text x="0" y="${y(v) + 4}">${Math.round(v)}</text><path d="M42 ${y(v)}H${w}" stroke="#a9bbb0"/>`).join('')}</g><path d="${values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('')}" fill="none" stroke="#1f4a3f" stroke-width="2.5" stroke-linejoin="round"/></svg>`;
  return box;
}
