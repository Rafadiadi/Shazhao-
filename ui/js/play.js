import { t, said } from './text.js';
import { h, call, attempt, confirmBox } from './base.js';
import { Board, moveList } from './board.js';
import { go } from './app.js';

export async function play() {
  const { current } = await call('home');
  return current ? table(current.level, current.side, current.moves) : setup();
}

async function setup() {
  const { levels, advice } = await call('levels');
  const last = Math.max(advice, 1);
  const form = h('form', { onsubmit: e => {
    e.preventDefault();
    const data = new FormData(form), side = data.get('side') === 'acak' ? Math.floor(Math.random() * 2) : +data.get('side');
    attempt(async () => { await call('keep', { level: +data.get('level'), side, moves: [] }); go('main'); });
  } },
    h('h1', {}, t('pick-title')),
    h('div', { class: 'levels', role: 'radiogroup', 'aria-label': t('pick-label') }, levels.map((level, i) => h('label', {},
      h('input', { type: 'radio', name: 'level', value: String(i + 1), checked: i + 1 === last }),
      h('b', {}, t(`level-${i + 1}`)),
      h('span', { class: 'about soft' }, t(`level-${i + 1}-about`), i + 1 === advice && advice > 1 && t('pick-ready')),
      h('span', { class: 'num soft record' }, level.played > 0 && t('pick-won', level.won, level.played)),
      h('span', { class: 'num soft' }, level.rating ? t('pick-rating', level.rating) : t('pick-below'))))),
    h('fieldset', {}, h('legend', {}, t('play-as')), h('div', { class: 'row' }, [['0', t('white')], ['1', t('black')], ['acak', t('random')]].map(([value, label], i) => h('label', {}, h('input', { type: 'radio', name: 'side', value, checked: i === 0 }), label)))),
    h('p', { style: 'margin-top:1.2rem' }, h('button', { class: 'button main big' }, t('pick-start'))),
    h('p', { class: 'soft', style: 'margin-top:1.4rem;max-width:60ch' }, t('pick-note')));
  return { node: form };
}

async function table(level, side, moves) {
  const rival = t(`level-${level}`);
  let alive = true, shown = null, hints = [], state, thinking = false, end = null, asking = 0;
  const board = new Board({ side, onmove: move => { moves.push(move); hints = []; shown = null; step(); } });
  const panel = h('div', { class: 'side' });

  async function step() {
    await attempt(async () => {
      state = await call('position', { moves });
      if (!alive) return;
      draw();
      if (state.over) return finish();
      await call('keep', { level, side, moves });
      if (state.turn === side) return;
      thinking = true; draw();
      const [move] = await Promise.all([call('reply', { moves, level }), new Promise(r => setTimeout(r, 450))]);
      thinking = false;
      if (!alive || end) return;
      moves.push(move);
      await step();
    });
    if (thinking) { thinking = false; if (alive) draw(); }
  }

  async function finish(resigned = false) {
    end = await call('finish', { level, side, moves, resigned, rival, player: t('you') });
    if (!alive) return;
    if (end.result === ['1-0', '0-1'][side]) board.seal();
    side_();
  }

  async function view(ply) {
    shown = ply >= moves.length ? null : ply;
    if (shown === null) return draw();
    const past = await call('position', { moves: moves.slice(0, ply) });
    board.show(past.fen, { last: moves[ply - 1], check: past.check, quiet: true });
    side_();
  }

  function draw() {
    const mine = state.turn === side && !state.over && !end;
    board.show(state.fen, { legal: mine ? state.legal : [], last: moves.at(-1), check: state.check, marks: hints.length > 1 ? [hints.squares[0]].concat(hints.length > 2 ? hints.squares[1] : []) : [] });
    side_();
  }

  async function hint() {
    const mine = ++asking, before = moves.length;
    await attempt(async () => {
      if (!hints.all) {
        const answer = await call('hint', { moves });
        if (!alive || mine !== asking || moves.length !== before) return;
        hints = []; hints.all = answer.hints; hints.squares = answer.squares;
      }
      hints.push(hints.all[hints.length]);
      draw();
    });
  }

  async function undo() {
    // Back to the player's own previous turn.
    do moves.pop(); while (moves.length && moves.length % 2 !== side);
    hints = []; asking++;
    if (moves.length === 0 && side === 1) return step();
    state = await call('position', { moves });
    await call('keep', { level, side, moves });
    draw();
  }

  function side_() {
    const mine = state.turn === side && !thinking, canUndo = moves.length > side + (mine ? 1 : 0) && mine;
    panel.replaceChildren(...[
      h('div', {}, h('div', { class: 'name' }, rival), h('p', { class: 'soft', role: 'status' }, end ? '' : shown !== null ? t('play-past') : thinking ? t('play-thinking') : state.check ? t('play-check') : t('play-turn'))),
      end && h('div', { class: 'answer', role: 'status' },
        h('h2', {}, end.result === '1/2-1/2' ? t('draw') : end.result === ['1-0', '0-1'][side] ? t('won') : t('lost')),
        h('p', {}, t(end.reason)),
        h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => go('ulasan', { id: end.id }) }, t('play-review')), h('button', { class: 'button', onclick: () => go('main') }, t('play-again')))),
      moves.length > 0 && moveList(state.sans, shown ?? moves.length, view),
      shown !== null && h('button', { class: 'button', onclick: () => view(moves.length) }, t('play-back')),
      hints.length > 0 && !end && h('ol', { class: 'hints', 'aria-live': 'polite' }, hints.map(text => h('li', {}, said(text)))),
      !end && shown === null && h('div', { class: 'row' },
        h('button', { class: 'button', disabled: !mine || hints.length === 3, onclick: hint }, hints.length === 0 ? t('hint-ask-1') : hints.length === 1 ? t('hint-ask-2') : t('hint-ask-3')),
        h('button', { class: 'button', disabled: !canUndo, onclick: () => attempt(undo) }, t('undo')),
        h('button', { class: 'button', disabled: thinking, onclick: async () => { if (moves.length < 2) { await call('keep', {}); go('main'); } else if (await confirmBox(t('resign-title'), t('resign-text'), t('resign'))) attempt(() => finish(true)); } }, moves.length < 2 ? t('other-rival') : t('resign'))),
    ].filter(Boolean));
  }

  state = await call('position', { moves });
  draw();
  if (state.over) finish(); else if (state.turn !== side) step();
  return { node: h('div', { class: 'table' }, h('div', {}, board.node), panel), stop: () => { alive = false; } };
}
