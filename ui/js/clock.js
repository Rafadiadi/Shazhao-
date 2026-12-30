// Chess clocks. A tempo is "minutes+seconds per move"; an empty one means no
// clock. Each side's first move costs no time, as in core/src/clock.rs.
import { t } from './text.js';

const FREE = 2;
export const tempos = { bullet: ['1+0', '2+1'], blitz: ['3+2', '5+0'], rapid: ['10+0', '15+10'] };

export function parse(tempo) {
  if (!tempo) return null;
  const [minutes, seconds] = tempo.split('+').map(Number), base = minutes * 60000, gain = seconds * 1000, whole = base + 40 * gain;
  return { base, gain, kind: whole < 180000 ? 'bullet' : whole < 600000 ? 'blitz' : 'rapid' };
}

/** "Blitz 5+0", or nothing without a clock. */
export const tempoName = tempo => tempo ? `${t(`tempo-${parse(tempo).kind}`)} ${tempo}` : '';

/** Milliseconds left for a side after these moves. */
export const left = (clock, spent, side) => spent.reduce((sum, ms, i) => i >= FREE && i % 2 === side ? sum + clock.gain - ms : sum, clock.base);
export const started = moves => moves.length >= FREE;

export function face(ms) {
  const tenths = Math.max(0, Math.ceil(ms / 100));
  if (tenths < 100) return `0:0${Math.floor(tenths / 10)}.${tenths % 10}`;
  const seconds = Math.ceil(tenths / 10);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

/** What the clock says about one move of a finished game. */
export function moveTime(game, ply) {
  const clock = parse(game.tempo), used = game.spent?.[ply];
  if (!clock || used === undefined || ply < FREE) return null;
  const before = left(clock, game.spent.slice(0, ply), game.side);
  // Under a hundredth of the clock while plenty was left. Bullet is always rushed.
  const rushed = clock.kind !== 'bullet' && used < clock.base / 100 && before > clock.base / 5;
  return t('time-used', t('seconds', Math.round(used / 1000)), face(before)) + (rushed ? ' ' + t('time-rushed') : '');
}

/** Where the player's time went over a whole game. */
export function gameTime(game, sans) {
  const clock = parse(game.tempo);
  if (!clock) return null;
  const own = game.spent.map((ms, ply) => ({ ms, ply })).filter(x => x.ply >= FREE && x.ply % 2 === game.side);
  if (!own.length) return null;
  const longest = own.reduce((a, b) => b.ms > a.ms ? b : a), number = ply => Math.floor(ply / 2) + 1;
  let sum = 0;
  const half = own.find(x => (sum += x.ms) > clock.base / 2);
  return t('time-longest', t('seconds', Math.round(longest.ms / 1000)), number(longest.ply), sans[longest.ply]) + (half ? ' ' + t('time-half', number(half.ply)) : '');
}
