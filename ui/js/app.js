import { t, speak } from './text.js';
import { h, call, settings, attempt } from './base.js';
import { home } from './home.js';
import { play } from './play.js';
import { games } from './review.js';
import { practice } from './practice.js';
import { progress } from './progress.js';
import { preferences } from './settings.js';

const screens = { beranda: home, main: play, ulasan: games, latihan: practice, perkembangan: progress, pengaturan: preferences };
const main = document.getElementById('main'), nav = document.getElementById('nav');
let leave = null, visit = 0;

export async function go(name, options = {}) {
  leave?.(); leave = null;
  const mine = ++visit;
  for (const button of nav.querySelectorAll('button')) button.dataset.name === name ? button.setAttribute('aria-current', 'page') : button.removeAttribute('aria-current');
  await attempt(async () => {
    // A screen that finishes loading after the player went elsewhere is dropped.
    const { node, stop } = await screens[name](options);
    if (mine !== visit) { stop?.(); return; }
    main.replaceChildren(...[node].flat());
    main.scrollTop = 0;
    leave = stop;
  });
}

/** Draws the menu in the current language. */
export function menu() {
  speak(settings.language);
  nav.setAttribute('aria-label', t('nav-label'));
  nav.replaceChildren(h('div', { class: 'brand' }, 'Shāzhāo', h('span', { class: 'han', lang: 'zh' }, '杀招')),
  ...Object.keys(screens).map(name => h('button', { type: 'button', 'data-name': name, class: name === 'pengaturan' ? 'last' : undefined, onclick: () => go(name) }, t(`nav-${name}`))));
}
attempt(async () => { Object.assign(settings, await call('settings')); menu(); await go('beranda'); });
