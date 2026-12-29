import { h, call, settings, attempt } from './base.js';
import { home } from './home.js';
import { play } from './play.js';
import { games } from './review.js';
import { practice } from './practice.js';
import { progress } from './progress.js';
import { preferences } from './settings.js';

const screens = { beranda: ['Beranda', home], main: ['Main', play], ulasan: ['Ulasan', games], latihan: ['Latihan', practice], perkembangan: ['Perkembangan', progress], pengaturan: ['Pengaturan', preferences] };
const main = document.getElementById('main'), nav = document.getElementById('nav');
let leave = null, visit = 0;

export async function go(name, options = {}) {
  leave?.(); leave = null;
  const mine = ++visit;
  for (const button of nav.querySelectorAll('button')) button.dataset.name === name ? button.setAttribute('aria-current', 'page') : button.removeAttribute('aria-current');
  await attempt(async () => {
    // A screen that finishes loading after the player went elsewhere is dropped.
    const { node, stop } = await screens[name][1](options);
    if (mine !== visit) { stop?.(); return; }
    main.replaceChildren(...[node].flat());
    main.scrollTop = 0;
    leave = stop;
  });
}

nav.append(h('div', { class: 'brand' }, 'Shāzhāo', h('span', { class: 'han', lang: 'zh' }, '杀招')),
  ...Object.entries(screens).map(([name, [label]]) => h('button', { type: 'button', 'data-name': name, class: name === 'pengaturan' ? 'last' : undefined, onclick: () => go(name) }, label)));
attempt(async () => { Object.assign(settings, await call('settings')); await go('beranda'); });
