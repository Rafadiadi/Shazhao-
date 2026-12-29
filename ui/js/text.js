// Turns keys into sentences of the chosen language. A new language is one more
// file in ui/lang, added to this list.
import * as id from '../lang/id.js';
import * as en from '../lang/en.js';
export const languages = { id, en };
let now = en;

/** An empty choice follows the system; other systems than Indonesian ones get English. */
export function speak(choice) {
  const code = languages[choice] ? choice : /^(id|ms)\b/i.test(navigator.language) ? 'id' : 'en';
  now = languages[code];
  document.documentElement.lang = code;
}

const capital = text => text.charAt(0).toUpperCase() + text.slice(1);
/** Values from the engine look like {step: {...}} or {yours: ['n', 'e5']}. */
function item(value) {
  if (value === null || typeof value !== 'object') return String(value);
  const [kind, content] = Object.entries(value)[0];
  if (kind === 'text' || kind === 'number') return String(content);
  return now.say[kind](kind === 'list' ? content.map(item) : content);
}
export function t(key, ...args) {
  const text = now.text[key];
  if (text === undefined) { console.error(`no text for ${key}`); return key; }
  if (typeof text === 'function') return text(...args);
  return text.replace(/\{(\^?)(\d)\}/g, (_, up, i) => up ? capital(item(args[i])) : item(args[i]));
}
/** A sentence from the engine; version 0.1 stored finished text instead. */
export const said = sentence => typeof sentence === 'string' ? sentence : t(sentence.key, ...sentence.args);
export const squareName = (square, piece, white) => now.say.square(square, piece, white);
export const pieceName = piece => capital(now.say.name(piece));
/** Errors arrive as "error-key|detail|detail". */
export function failure(error) {
  const [key, ...details] = typeof error === 'string' ? error.split('|') : [''];
  return now.text[key] ? t(key, ...details) : t('error');
}
