import { h, settings, tap } from './base.js';

const names = { p: 'pion', n: 'kuda', b: 'gajah', r: 'benteng', q: 'menteri', k: 'raja' };
const files = 'abcdefgh';

export function placement(fen) {
  const pieces = {};
  fen.split(' ')[0].split('/').forEach((row, i) => { let file = 0; for (const c of row) { if (c >= '1' && c <= '8') file += +c; else pieces[files[file++] + (8 - i)] = c; } });
  return pieces;
}

/**
 * A board that shows a position and asks for a move.
 * show(fen, { legal, turn, last, check, marks }); onmove(uci) runs for a legal move.
 */
export class Board {
  constructor({ side = 0, onmove = null } = {}) {
    this.side = side; this.onmove = onmove; this.legal = []; this.pieces = {}; this.images = new Map(); this.chosen = null; this.focus = null;
    this.squares = h('div', { class: 'squares', role: 'grid', 'aria-label': 'Papan catur' });
    this.layer = h('div', { class: 'pieces' });
    this.node = h('div', { class: 'board' }, this.squares, this.layer);
    this.squares.addEventListener('pointerdown', e => this.press(e));
    this.squares.addEventListener('keydown', e => this.key(e));
    this.build();
  }

  build() {
    this.cells = {};
    const order = [...Array(64).keys()].map(i => this.side ? files[7 - i % 8] + (1 + (i >> 3)) : files[i % 8] + (8 - (i >> 3)));
    this.focus ??= this.side ? 'e8' : 'e1';
    this.squares.replaceChildren(...order.map((name, i) => {
      const dark = (files.indexOf(name[0]) + +name[1]) % 2 === 1;
      return this.cells[name] = h('button', { type: 'button', role: 'gridcell', class: `square${dark ? ' dark' : ''}`, 'data-square': name, tabindex: name === this.focus ? '0' : '-1' },
        settings.coordinates && i >= 56 && h('i', { class: 'file' }, name[0]), settings.coordinates && i % 8 === 0 && h('i', { class: 'rank' }, name[1]));
    }));
  }

  turnTo(side) { if (side === this.side) return; this.side = side; this.focus = null; this.build(); this.images.forEach(x => x.remove()); this.images.clear(); this.pieces = {}; }

  place(image, name) {
    const x = files.indexOf(name[0]), y = 8 - +name[1];
    image.style.transform = `translate(${(this.side ? 7 - x : x) * 100}%, ${(this.side ? 7 - y : y) * 100}%)`;
  }

  show(fen, { legal = [], last = null, check = null, marks = [], quiet = false } = {}) {
    const next = placement(fen), before = this.pieces;
    const gone = Object.keys(before).filter(s => next[s] !== before[s]), fresh = Object.keys(next).filter(s => next[s] !== before[s]);
    const taken = Object.keys(before).length > Object.keys(next).length;
    const free = gone.map(s => [s, before[s], this.images.get(s)]);
    gone.forEach(s => this.images.delete(s));
    for (const square of fresh) {
      const promoted = last && last.length > 4 && last.slice(2, 4) === square;
      let i = free.findIndex(x => x && x[1] === next[square] && x[2]);
      if (promoted) i = free.findIndex(x => x && x[0] === last.slice(0, 2) && x[2]);
      let image;
      if (i >= 0) { image = free[i][2]; free[i] = null; if (promoted) image.src = picture(next[square]); }
      else { image = h('img', { src: picture(next[square]), alt: '', draggable: 'false' }); this.layer.append(image); }
      this.images.set(square, image);
      this.place(image, square);
    }
    free.forEach(x => x?.[2]?.remove());
    if (!quiet && gone.length && fresh.length && fresh.length <= 2) tap(taken);
    this.pieces = next; this.legal = legal; this.chosen = null;
    this.turn = fen.split(' ')[1] === 'b' ? 1 : 0;
    this.node.querySelector('.seal')?.remove();
    for (const [name, cell] of Object.entries(this.cells)) {
      const piece = next[name];
      cell.classList.toggle('last', !!last && (last.startsWith(name) || last.slice(2, 4) === name));
      cell.classList.toggle('check', check === name);
      cell.classList.toggle('mark', marks.includes(name));
      cell.classList.toggle('own', !!this.onmove && legal.some(m => m.startsWith(name)));
      cell.setAttribute('aria-label', piece ? `${name}, ${names[piece.toLowerCase()]} ${piece < 'a' ? 'putih' : 'hitam'}` : name);
    }
    this.goals();
  }

  mark(squares) { for (const [name, cell] of Object.entries(this.cells)) cell.classList.toggle('mark', squares.includes(name)); }
  seal() { this.node.querySelector('.seal')?.remove(); this.node.append(h('div', { class: 'seal han', 'aria-hidden': 'true' }, '杀招')); }
  lock() { this.legal = []; this.chosen = null; this.goals(); for (const cell of Object.values(this.cells)) cell.classList.remove('own'); }

  goals() {
    for (const [name, cell] of Object.entries(this.cells)) {
      const goal = this.chosen && this.legal.some(m => m.startsWith(this.chosen + name));
      cell.classList.toggle('goal', !!goal && (settings.showMoves || false));
      cell.classList.toggle('taken', !!goal && !!this.pieces[name]);
      cell.classList.toggle('chosen', name === this.chosen);
    }
  }

  async pick(square) {
    if (!this.onmove) return;
    const moves = this.chosen ? this.legal.filter(m => m.startsWith(this.chosen + square)) : [];
    if (moves.length) {
      let move = moves[0];
      if (moves.length > 1) { const kind = await this.promotion(); if (!kind) { this.chosen = null; this.goals(); return; } move = moves.find(m => m.endsWith(kind)); }
      this.lock();
      this.onmove(move);
      return;
    }
    this.chosen = square !== this.chosen && this.legal.some(m => m.startsWith(square)) ? square : null;
    this.goals();
  }

  promotion() {
    return new Promise(resolve => {
      const done = kind => { box.remove(); resolve(kind); };
      const white = this.turn === 0;
      const box = h('div', { class: 'promote', role: 'dialog', 'aria-label': 'Pilih bidak promosi', onclick: e => { if (e.target === box) done(null); }, onkeydown: e => { if (e.key === 'Escape') done(null); } },
        [...'qrbn'].map(kind => h('button', { type: 'button', 'aria-label': names[kind], onclick: () => done(kind) }, h('img', { src: picture(white ? kind.toUpperCase() : kind), alt: '' }))));
      this.node.append(box);
      box.firstChild.focus();
    });
  }

  press(e) {
    const square = e.target.closest('.square')?.dataset.square;
    if (!square || e.button !== 0 || !this.onmove) return;
    this.setFocus(square);
    const image = this.images.get(square), mine = this.legal.some(m => m.startsWith(square));
    if (!mine) { this.pick(square); return; }
    const already = this.chosen === square;
    if (!already) this.pick(square);
    const box = this.node.getBoundingClientRect(), size = box.width / 8;
    let moved = false;
    const drag = event => {
      if (!moved && Math.hypot(event.clientX - e.clientX, event.clientY - e.clientY) < 5) return;
      moved = true; image.classList.add('held');
      image.style.transform = `translate(${event.clientX - box.left - size / 2}px, ${event.clientY - box.top - size / 2}px)`;
    };
    const drop = event => {
      removeEventListener('pointermove', drag); removeEventListener('pointerup', drop); removeEventListener('pointercancel', drop);
      image.classList.remove('held');
      if (!moved) { if (already) this.pick(square); return; }
      this.place(image, square);
      const x = Math.floor((event.clientX - box.left) / size), y = Math.floor((event.clientY - box.top) / size);
      if (event.type === 'pointerup' && x >= 0 && x < 8 && y >= 0 && y < 8) {
        const target = this.side ? files[7 - x] + (y + 1) : files[x] + (8 - y);
        if (target !== square && this.legal.some(m => m.startsWith(square + target))) this.pick(target);
      }
    };
    addEventListener('pointermove', drag); addEventListener('pointerup', drop); addEventListener('pointercancel', drop);
  }

  setFocus(square) { this.cells[this.focus]?.setAttribute('tabindex', '-1'); this.focus = square; this.cells[square].setAttribute('tabindex', '0'); }

  key(e) {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
    if (step) {
      e.preventDefault(); e.stopPropagation();
      const turn = this.side ? -1 : 1, x = files.indexOf(this.focus[0]) + step[0] * turn, y = +this.focus[1] + step[1] * turn;
      if (x >= 0 && x < 8 && y > 0 && y < 9) { this.setFocus(files[x] + y); this.cells[this.focus].focus(); }
    } else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); this.pick(this.focus); }
    else if (e.key === 'Escape') { this.chosen = null; this.goals(); }
  }
}

const picture = c => `pieces/${c < 'a' ? 'w' : 'b'}${c.toUpperCase()}.svg`;

/** The list of moves; choose(ply) shows the position after that many moves. */
export function moveList(sans, current, choose, slips = []) {
  const list = h('div', { class: 'moves', 'aria-label': 'Daftar langkah' });
  sans.forEach((san, i) => {
    if (i % 2 === 0) list.append(h('span', {}, `${i / 2 + 1}.`));
    list.append(h('button', { type: 'button', class: slips.includes(i) ? 'slip' : undefined, 'aria-current': current === i + 1 ? 'true' : undefined, onclick: () => choose(i + 1) }, san));
  });
  requestAnimationFrame(() => { const now = list.querySelector('[aria-current]'); if (now) list.scrollTop = now.offsetTop - list.offsetTop - 60; });
  return list;
}
