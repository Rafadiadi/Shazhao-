import { t, said } from './text.js';
import { h, call, attempt, puzzleThemes } from './base.js';
import { Board } from './board.js';
import { go } from './app.js';

export async function practice(options) {
  const cards = await call('card');
  const tab = options.tab ?? (options.theme || !cards.left ? 'soal' : 'ulang');
  let alive = true;
  const body = h('div', {});
  const tabs = h('div', { class: 'steps', style: 'margin-bottom:1.2rem' },
    h('button', { type: 'button', 'aria-current': tab === 'ulang' ? 'page' : undefined, onclick: () => go('latihan', { tab: 'ulang' }) }, t('tab-cards', cards.left)),
    h('button', { type: 'button', 'aria-current': tab === 'soal' ? 'page' : undefined, onclick: () => go('latihan', { tab: 'soal' }) }, t('tab-puzzles')));
  const live = () => alive;
  if (tab === 'ulang') await repeat(body, cards, live); else await puzzles(body, options.theme ?? '', live);
  return { node: [tabs, body], stop: () => { alive = false; } };
}

async function repeat(body, d, live) {
  if (!d.card) {
    body.replaceChildren(h('h1', {}, d.total ? t('cards-done') : t('cards-none')),
      h('p', { style: 'margin:.6rem 0 1.2rem;max-width:60ch' }, d.total ? t('cards-done-text', t('in-days', d.nextIn)) : t('cards-none-text')),
      h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => go(d.total ? 'latihan' : 'main', { tab: 'soal' }) }, d.total ? t('home-puzzles-go') : t('play-one'))));
    return;
  }
  const { card } = d, side = card.board.turn;
  const board = new Board({ side, onmove: answer }), panel = h('div', { class: 'side' });
  let failed = false;
  const ask = (text, bad) => panel.replaceChildren(h('h2', {}, side ? t('black-moves') : t('white-moves')), h('p', { class: 'soft' }, t('card-from', card.rival, card.date)), h('div', { class: bad ? 'answer bad' : '', role: 'status' }, h('p', {}, text)), h('div', { class: 'row' }, h('button', { class: 'button', onclick: () => answer('') }, t('show-answer'))));
  const start = () => board.show(card.fen, { legal: card.board.legal, check: card.board.check, quiet: true });
  const more = async () => { const next = await call('card'); if (live()) await repeat(body, next, live); };

  function answer(move) {
    attempt(async () => {
      if (move) ask(t('checking'));
      const r = await call('answer_card', { id: card.id, answer: move, failed });
      if (!live()) return;
      if (!r.verdict.correct && move) { failed = true; start(); return ask(t('not-yet', said(r.verdict.text)), true); }
      board.onmove = null;
      board.show(r.after.fen, { last: move || null, marks: move ? [] : [r.verdict.best.slice(0, 2), r.verdict.best.slice(2, 4)] });
      if (move) board.seal();
      panel.replaceChildren(h('div', { class: move ? 'answer good' : 'answer', role: 'status' }, h('h2', {}, move ? t('found') : t('answer-is', r.verdict.best_san)), h('p', {}, said(r.verdict.text))),
        h('p', {}, t('review-in-game', card.played, said(r.why.text))),
        h('p', { class: 'soft' }, r.learned ? t('card-learned') : t('card-back', t('in-days', r.back))),
        h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => attempt(more) }, t('next'))));
      panel.querySelector('.button').focus();
    });
  }
  start(); ask(t('card-ask'));
  body.replaceChildren(h('div', { class: 'table' }, h('div', {}, board.node), panel));
}

async function puzzles(body, theme, live) {
  const board = new Board({}), panel = h('div', { class: 'side' });
  let d, step, failed, busy;
  const picker = h('select', { 'aria-label': t('puzzle-kind'), class: 'button', onchange: () => { theme = picker.value; attempt(load); } },
    h('option', { value: '' }, t('puzzle-mixed')), puzzleThemes.map(key => h('option', { value: key, selected: key === theme }, t(key))));
  if (theme.includes(',')) picker.append(h('option', { value: theme, selected: true }, t('puzzle-needed')));

  const rating = value => h('p', { class: 'soft' }, t('puzzle-rating', value, d.todayCount + 1));
  const ask = (title, text, kind) => panel.replaceChildren(h('h2', {}, title), h('div', { class: kind ? `answer ${kind}` : '', role: 'status' }, h('p', {}, text)), h('div', { class: 'row' }, h('button', { class: 'button', onclick: () => answer('') }, t('show-answer')), picker), rating(d.rating));

  async function load() {
    d = await call('puzzle', { theme });
    if (!live()) return;
    step = 1; failed = false; busy = false;
    board.turnTo(d.side);
    board.onmove = null;
    board.show(d.before, { quiet: true });
    ask(d.side ? t('black-moves') : t('white-moves'), d.because ? t('puzzle-because', t(d.because).toLowerCase()) : t('puzzle-find'));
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
        return ask(t('puzzle-wrong'), t('puzzle-again', r.text ? said(r.text) : ''), 'bad');
      }
      if (!move) {
        failed = true; board.onmove = null;
        board.show(d.board.fen, { marks: [r.best.slice(0, 2), r.best.slice(2, 4)], quiet: true });
        return end(t('answer-is', r.bestSan), t('puzzle-look'), false, r.theme);
      }
      board.onmove = null;
      board.show(r.after.fen, { last: move });
      if (r.finished) { board.seal(); return end(t('found'), failed ? t('puzzle-late') : t('puzzle-seen'), true, r.theme); }
      step += 2;
      ask(t('puzzle-right'), t('puzzle-reply'), 'good');
      setTimeout(() => { if (live() && d === mine) turn(r.board, r.reply); }, 450);
    }).finally(() => { busy = false; });
  }
  function end(title, text, good, kind) {
    const next = h('button', { class: 'button main', onclick: () => attempt(load) }, t('puzzle-next'));
    panel.replaceChildren(h('div', { class: `answer${good ? ' good' : ''}`, role: 'status' }, h('h2', {}, title), h('p', {}, text), h('p', { class: 'soft' }, t('puzzle-theme', t(kind)))), h('div', { class: 'row' }, next, picker),
      h('p', { class: 'soft' }, t('puzzle-level', d.rating, d.change ? ` (${d.change > 0 ? '+' : '−'}${Math.abs(d.change)})` : '')));
    next.focus();
  }
  body.replaceChildren(h('div', { class: 'table' }, h('div', {}, board.node), panel));
  await load();
}
