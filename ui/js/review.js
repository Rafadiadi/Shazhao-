import { t, said } from './text.js';
import { h, call, attempt, confirmBox } from './base.js';
import { Board, moveList } from './board.js';
import { go } from './app.js';
import { tempoName, moveTime, gameTime } from './clock.js';

export async function games(options) {
  if (options.id) return review(options.id);
  if (options.import) return importer();
  const list = await call('games');
  return { node: h('div', {},
    h('h1', {}, t('games-title')),
    h('p', { style: 'margin-top:.6rem;max-width:60ch' }, list.length ? t('games-pick') : t('games-none')),
    h('div', { class: 'row', style: 'margin-top:1rem' }, h('button', { class: 'button main', onclick: () => go('ulasan', { import: true }) }, t('games-import'))),
    list.length > 0 && h('ul', { class: 'list' }, list.map(g => {
      const won = g.result === ['1-0', '0-1'][g.side], drawn = g.result === '1/2-1/2';
      return h('li', {},
        h('div', {}, h('button', { class: 'open', onclick: () => go('ulasan', { id: g.id }) }, `${g.white} – ${g.black}`), h('div', { class: 'soft' }, t('games-length', g.date, Math.ceil(g.moves / 2)), g.tempo && `, ${tempoName(g.tempo)}`)),
        h('span', {}, g.result === '*' ? t('result-none') : won ? t('result-won') : drawn ? t('draw') : t('result-lost')),
        h('span', { class: 'soft' }, g.reviewed ? g.accuracy ? t('games-accuracy', Math.round(g.accuracy)) : t('games-reviewed') : t('games-unread')),
        h('button', { class: 'link', 'aria-label': t('games-delete-label', g.white, g.black), onclick: async () => { if (await confirmBox(t('games-delete'), t('games-delete-text'), t('delete'))) { await attempt(() => call('delete_game', { id: g.id })); go('ulasan'); } } }, t('delete')));
    }))) };
}

function importer() {
  const text = h('textarea', { name: 'pgn', required: true, placeholder: '1. e4 e5 2. Nf3 Nc6 …', spellcheck: 'false' });
  const form = h('form', { class: 'form', style: 'margin-top:1.2rem', onsubmit: e => {
    e.preventDefault();
    attempt(async () => { const { id } = await call('import', { pgn: text.value, side: +new FormData(form).get('side') }); go('ulasan', { id }); });
  } },
    h('label', { class: 'field' }, t('import-text'), text),
    h('label', { class: 'field' }, t('import-file'), h('input', { type: 'file', accept: '.pgn,.txt', onchange: async e => { const file = e.target.files[0]; if (file) text.value = await file.text(); } })),
    h('fieldset', {}, h('legend', {}, t('play-as')), h('div', { class: 'row' }, h('label', {}, h('input', { type: 'radio', name: 'side', value: '0', checked: true }), t('white')), h('label', {}, h('input', { type: 'radio', name: 'side', value: '1' }), t('black')))),
    h('div', { class: 'row' }, h('button', { class: 'button main' }, t('import-go')), h('button', { class: 'button', type: 'button', onclick: () => go('ulasan') }, t('cancel'))));
  return { node: h('div', {}, h('h1', {}, t('import-title')), h('p', { style: 'margin-top:.6rem;max-width:60ch' }, t('import-how')), form) };
}

async function review(id) {
  let alive = true, d;
  const bar = h('progress', { max: 1, value: 0, 'aria-label': t('review-bar') });
  const page = h('div', {}, h('h1', {}, t('review-title')), h('p', { style: 'margin:.6rem 0 1rem' }, t('review-text')), h('div', { style: 'max-width:28rem' }, bar));
  attempt(async () => {
    try { d = await call('review', { id }, x => { bar.value = x; }); } catch (error) { if (alive) go('ulasan'); throw error; }
    if (alive) open();
  });

  function open() {
    const { game, sans, fens, review: r } = d, side = game.side, board = new Board({ side });
    const panel = h('div', { class: 'side' }), slips = r.moments.map(m => m.ply), done = new Set();
    const good = r.good, stops = [...r.moments.map((m, i) => ({ label: r.moments.length > 1 ? t('review-moment', i + 1) : t('review-only'), m })), ...(good ? [{ label: t('review-good'), good }] : []), { label: t('review-whole') }];
    let at = 0;
    const tabs = () => h('div', { class: 'steps' }, stops.map((s, i) => h('button', { type: 'button', 'aria-current': i === at ? 'step' : undefined, onclick: () => { at = i; show(); } }, s.label)));
    const next = () => at < stops.length - 1 && h('button', { class: 'button main', onclick: () => { at++; show(); } }, t('next'));
    const number = ply => Math.floor(ply / 2) + 1;

    function show() {
      const stop = stops[at];
      board.onmove = null;
      if (stop.good) {
        attempt(async () => {
          board.show(fens[good.ply + 1], { last: good.played, quiet: true }); board.seal();
          fill(h('h2', {}, t('review-move', number(good.ply), good.san)), h('p', {}, said(good.text)), h('p', { class: 'soft' }, t('review-good-text')), h('div', { class: 'row' }, next()));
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
        fill(h('h2', {}, said(m.why.title)), h('p', {}, t('review-you-played', m.played_san, said(m.why.text))), clocked(m), h('div', { class: 'answer' }, h('h3', {}, t('review-better', m.best_san)), h('p', {}, said(m.why.better))), h('p', { class: 'soft' }, t('review-returns')), h('div', { class: 'row' }, next()));
      };
      const clocked = m => { const text = moveTime(game, m.ply); return text && h('p', { class: 'soft' }, text); };
      const ask = text => fill(h('h2', {}, t('review-played-at', number(m.ply), m.played_san)), h('p', {}, text), clocked(m), h('div', { class: 'row' }, h('button', { class: 'button', onclick: reveal }, t('show-answer'))));
      const answer = move => attempt(async () => {
        ask(t('checking'));
        if (move === m.played) { start(); return ask(t('review-same')); }
        const { verdict, after } = await call('try', { start: m.fen, answer: move });
        if (!alive || stops[at].m !== m) return;
        if (!verdict.correct) { start(); return ask(t('not-yet', said(verdict.text))); }
        done.add(m);
        board.onmove = null; board.show(after.fen, { last: move }); board.seal();
        fill(h('h2', {}, t('found')), h('p', {}, said(verdict.text)), h('p', {}, t('review-in-game', m.played_san, said(m.why.text))), h('div', { class: 'row' }, next()));
      });
      if (stops[at].m !== m) return;
      if (done.has(m)) return reveal();
      start();
      ask(t('review-find'));
    }

    const moveOf = ply => game.moves[ply];

    function whole(ply) {
      board.onmove = null;
      const jump = n => whole(Math.max(0, Math.min(fens.length - 1, n)));
      board.show(fens[ply], { last: ply ? moveOf(ply - 1) : null, quiet: true });
      const [mine, theirs] = [r.accuracy[side], r.accuracy[1 - side]];
      fill(
        h('p', {}, mine ? t('review-accuracy', Math.round(mine), Math.round(theirs)) : t('review-short'), !r.moments.length && t('review-clean')),
        gameTime(game, sans) && h('p', {}, gameTime(game, sans)),
        graph(r.chances, side, ply, jump), moveList(sans, ply, jump, slips),
        h('div', { class: 'row' }, h('button', { class: 'button', disabled: ply === 0, onclick: () => jump(ply - 1) }, t('back')), h('button', { class: 'button', disabled: ply === fens.length - 1, onclick: () => jump(ply + 1) }, t('forward'))),
        h('p', { class: 'soft' }, t('review-legend')));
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
  box.innerHTML = `<svg class="graph" viewBox="0 0 ${w} ${tall}" role="img" aria-label="${t('review-graph')}"><path d="${line}L${w} ${tall}L0 ${tall}Z" fill="#9db8aa"/><path d="M0 ${tall / 2}H${w}" stroke="#46564f" stroke-dasharray="3 4"/><path d="${line}" fill="none" stroke="#1f4a3f" stroke-width="2"/><path d="M${x(ply)} 0V${tall}" stroke="#17211e" stroke-width="1.5"/></svg>`;
  return box;
}
