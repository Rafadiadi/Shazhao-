import { t } from './text.js';
import { h, call } from './base.js';
import { Board } from './board.js';
import { go } from './app.js';

export async function home() {
  const d = await call('home');
  const first = !d.games && !d.solvedToday && !d.current;
  const [title, text, label, act] = {
    continue: [t('home-continue', d.level ? t(`level-${d.level}`) : ''), t('home-continue-text'), t('home-continue-go'), () => go('main')],
    review: [t('home-review'), t('home-review-text'), t('home-review-go'), () => go('ulasan', { id: d.game })],
    cards: [t('home-cards', d.due), t('home-cards-text'), t('home-cards-go'), () => go('latihan')],
    puzzles: [t('home-puzzles'), t('home-puzzles-text', d.solvedToday), t('home-puzzles-go'), () => go('latihan', { tab: 'soal' })],
    play: first ? [t('home-first'), t('home-first-text'), t('home-play-go'), () => go('main')] : [t('home-play'), t('home-play-text'), t('home-play-go'), () => go('main')],
  }[d.next];
  const board = new Board({ side: d.side });
  board.show(d.fen, { quiet: true });
  board.node.setAttribute('inert', '');
  const facts = [[d.playedToday, t('fact-games', d.playedToday)], [d.solvedToday, t('fact-puzzles', d.solvedToday)], [d.due, t('fact-due', d.due)], [d.waiting, t('fact-waiting', d.waiting)]].filter(x => x[0] > 0);
  return { node: h('div', { class: 'home' },
    h('div', { class: 'words' },
      h('h1', {}, title), h('p', { class: 'lead' }, text),
      h('button', { class: 'button main big', type: 'button', onclick: act }, label),
      first && h('button', { class: 'link', type: 'button', onclick: () => go('ulasan', { import: true }) }, t('home-import')),
      facts.length > 0 && h('dl', {}, facts.map(([n, word]) => [h('dt', {}, String(n)), h('dd', {}, word)]))),
    board.node) };
}
