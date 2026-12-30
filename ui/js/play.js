import { t, said } from './text.js';
import { h, call, attempt, confirmBox } from './base.js';
import { Board, moveList } from './board.js';
import { go } from './app.js';
import { parse, tempos, left, started, face } from './clock.js';

export async function play() {
  const { current } = await call('home');
  return current ? table(current) : setup();
}

async function setup() {
  const { levels, advice, tempo: before } = await call('levels');
  const last = Math.max(advice, 1), time = (value, label, checked) => h('label', {}, h('input', { type: 'radio', name: 'tempo', value, checked }), label);
  const form = h('form', { onsubmit: e => {
    e.preventDefault();
    const data = new FormData(form), side = data.get('side') === 'acak' ? Math.floor(Math.random() * 2) : +data.get('side');
    attempt(async () => { await call('keep', { level: +data.get('level'), side, tempo: data.get('tempo'), moves: [] }); go('main'); });
  } },
    h('h1', {}, t('pick-title')),
    h('div', { class: 'levels', role: 'radiogroup', 'aria-label': t('pick-label') }, levels.map((level, i) => h('label', {},
      h('input', { type: 'radio', name: 'level', value: String(i + 1), checked: i + 1 === last }),
      h('b', {}, t(`level-${i + 1}`)),
      h('span', { class: 'about soft' }, t(`level-${i + 1}-about`), i + 1 === advice && advice > 1 && t('pick-ready')),
      h('span', { class: 'num soft record' }, level.played > 0 && t('pick-won', level.won, level.played)),
      h('span', { class: 'num soft' }, level.rating ? t('pick-rating', level.rating) : t('pick-below'))))),
    h('div', { class: 'choices' },
    h('fieldset', { class: 'tempos' }, h('legend', {}, t('tempo')),
      h('div', { class: 'row' }, time('', t('tempo-none'), !before), h('span', { class: 'soft' }, t('tempo-none-about'))),
      Object.entries(tempos).map(([kind, list]) => h('div', { class: 'row' }, h('b', {}, t(`tempo-${kind}`)), list.map(x => time(x, x, x === before)), h('span', { class: 'soft' }, t(`tempo-${kind}-about`))))),
    h('div', {}, h('fieldset', {}, h('legend', {}, t('play-as')), h('div', { class: 'row' }, [['0', t('white')], ['1', t('black')], ['acak', t('random')]].map(([value, label], i) => h('label', {}, h('input', { type: 'radio', name: 'side', value, checked: i === 0 }), label)))),
    h('p', { style: 'margin-top:1.2rem' }, h('button', { class: 'button main big' }, t('pick-start'))))),
    h('p', { class: 'soft', style: 'margin-top:1.4rem;max-width:60ch' }, t('pick-note')));
  return { node: form };
}

async function table({ level, side, moves, tempo = '', spent = [], used = 0 }) {
  const rival = t(`level-${level}`), clock = parse(tempo), advised = !clock || clock.kind === 'rapid';
  // `since` is when the side to move began to think.
  let since = performance.now() - used, ending = false;
  const thought = () => performance.now() - since, running = () => clock && !ending && started(moves);
  const time = who => left(clock, spent, who) - (running() && moves.length % 2 === who ? thought() : 0);
  const saved = () => ({ level, side, moves, tempo, spent, used: running() ? Math.round(thought()) : 0 });
  const faces = clock && [1 - side, side].map(who => ({ who, text: h('span', { role: 'timer' }) }));
  const clocks = clock && h('div', { class: 'clocks' }, faces.map(f => f.row = h('div', {}, h('span', {}, f.who === side ? t('you') : rival), f.text)));
  function show() {
    for (const { who, text, row } of faces) {
      const ms = time(who), now = face(ms);
      if (text.textContent !== now) text.textContent = now;
      row.className = `${running() && moves.length % 2 === who ? 'on' : ''} ${ms < Math.min(20000, clock.base / 6) ? 'low' : ''}`;
    }
  }
  let timer;
  const tick = () => { show(); if (running() && time(moves.length % 2) <= 0) finish({ flagged: true }); };
  /** Notes the time of the move about to be added. */
  function add(move) {
    if (clock) { spent.push(started(moves) ? Math.round(thought()) : 0); since = performance.now(); }
    moves.push(move);
  }
  let alive = true, shown = null, hints = [], state, thinking = false, end = null, asking = 0;
  const board = new Board({ side, onmove: move => { if (ending) return; if (running() && time(side) <= 0) return finish({ flagged: true }); add(move); hints = []; shown = null; step(); } });
  const panel = h('div', { class: 'side' });

  async function step() {
    await attempt(async () => {
      state = await call('position', { moves });
      if (!alive || ending) return;
      draw();
      if (state.over) return finish();
      await call('keep', saved());
      if (state.turn === side) return;
      thinking = true; draw();
      const start = performance.now(), { move, pace } = await call('reply', { moves, level, tempo, spent });
      await new Promise(r => setTimeout(r, pace - (performance.now() - start)));
      thinking = false;
      if (!alive || ending || running() && time(1 - side) <= 0) return;
      add(move);
      await step();
    });
    if (thinking) { thinking = false; if (alive && !ending) draw(); }
  }

  async function finish(how = {}) {
    if (ending) return;
    const last = saved();
    // Both clocks stop where they are.
    if (clock) { clearInterval(timer); show(); }
    ending = true;
    await attempt(async () => { end = await call('finish', { ...last, ...how, rival, player: t('you') }); });
    if (!end) { ending = false; return; }
    if (!alive) return;
    thinking = false; shown = null; draw();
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
    await call('keep', saved());
    draw();
  }

  function side_() {
    const mine = state.turn === side && !thinking, canUndo = !clock && moves.length > side + (mine ? 1 : 0) && mine;
    panel.replaceChildren(...[
      h('div', {}, clocks || h('div', { class: 'name' }, rival), h('p', { class: 'soft', role: 'status' }, end ? '' : shown !== null ? t('play-past') : thinking ? t('play-thinking') : state.check ? t('play-check') : t('play-turn'))),
      end && h('div', { class: 'answer', role: 'status' },
        h('h2', {}, end.result === '1/2-1/2' ? t('draw') : end.result === ['1-0', '0-1'][side] ? t('won') : t('lost')),
        h('p', {}, t(end.reason)),
        h('div', { class: 'row' }, h('button', { class: 'button main', onclick: () => go('ulasan', { id: end.id }) }, t('play-review')), h('button', { class: 'button', onclick: () => go('main') }, t('play-again')))),
      moves.length > 0 && moveList(state.sans, shown ?? moves.length, view),
      shown !== null && h('button', { class: 'button', onclick: () => view(moves.length) }, t('play-back')),
      hints.length > 0 && !end && h('ol', { class: 'hints', 'aria-live': 'polite' }, hints.map(text => h('li', {}, said(text)))),
      !end && shown === null && h('div', { class: 'row' },
        advised && h('button', { class: 'button', disabled: !mine || hints.length === 3, onclick: hint }, hints.length === 0 ? t('hint-ask-1') : hints.length === 1 ? t('hint-ask-2') : t('hint-ask-3')),
        !clock && h('button', { class: 'button', disabled: !canUndo, onclick: () => attempt(undo) }, t('undo')),
        h('button', { class: 'button', disabled: thinking && !clock, onclick: async () => { if (moves.length < 2) { await call('keep', {}); go('main'); } else if (await confirmBox(t('resign-title'), t('resign-text'), t('resign'))) finish({ resigned: true }); } }, moves.length < 2 ? t('other-rival') : t('resign'))),
    ].filter(Boolean));
  }

  state = await call('position', { moves });
  draw();
  if (clock) { timer = setInterval(tick, 100); tick(); }
  if (state.over) finish(); else if (state.turn !== side) step();
  return { node: h('div', { class: 'table' }, h('div', {}, board.node), panel), stop: () => { alive = false; clearInterval(timer); if (running()) call('keep', saved()).catch(console.error); } };
}
