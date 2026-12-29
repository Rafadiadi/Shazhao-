import { t, languages } from './text.js';
import { h, call, attempt, settings, desktop, notice, confirmBox } from './base.js';
import { go, menu } from './app.js';

export async function preferences() {
  const info = desktop ? await desktop('app_info') : null;
  const save = change => attempt(async () => Object.assign(settings, await call('settings', { settings: Object.assign(settings, change) })));
  const box = (key, label, note) => h('label', {}, h('input', { type: 'checkbox', checked: settings[key], onchange: e => save({ [key]: e.target.checked }) }), h('span', {}, label, note && h('div', { class: 'soft' }, note)));
  const check = h('button', { class: 'button', type: 'button', onclick: async () => {
    check.disabled = true; check.textContent = t('set-checking');
    try { if (!await desktop('check_update')) notice(t('set-latest')); } catch { notice(t('set-offline')); }
    check.disabled = false; check.textContent = t('set-check');
  } }, t('set-check'));
  return { node: h('div', {}, h('h1', {}, t('nav-pengaturan')),
    h('section', { class: 'form', style: 'margin-top:1.4rem' },
      h('label', { class: 'field' }, t('set-language'), h('select', { class: 'button', onchange: async e => { await save({ language: e.target.value }); menu(); go('pengaturan'); } }, h('option', { value: '' }, t('set-system')), Object.entries(languages).map(([code, language]) => h('option', { value: code, lang: code, selected: settings.language === code }, language.name)))),
      h('label', { class: 'field' }, t('set-name'), h('input', { type: 'text', value: settings.name, maxlength: '40', placeholder: t('set-name-hint'), onchange: e => save({ name: e.target.value }) })),
      box('sound', t('set-sound')), box('showMoves', t('set-goals')), box('coordinates', t('set-coordinates')),
      box('saveGames', t('set-save'), t('set-save-note')),
      desktop && h('div', { class: 'row' }, h('button', { class: 'button', type: 'button', onclick: () => attempt(() => desktop('open_games')) }, t('set-folder')))),
    desktop && h('section', { class: 'form' }, h('h2', {}, t('set-version')), h('p', {}, `Shāzhāo ${info.version}`),
      h('label', {}, h('input', { type: 'checkbox', checked: info.autoUpdate, onchange: e => attempt(() => desktop('set_auto_update', { enabled: e.target.checked })) }), h('span', {}, t('set-auto'), h('div', { class: 'soft' }, t('set-auto-note')))),
      h('div', { class: 'row' }, check)),
    h('section', { class: 'form' }, h('h2', {}, t('set-fair')), h('p', {}, t('set-fair-text'))),
    h('section', { class: 'form' }, h('h2', {}, t('set-data')), h('p', {}, t('set-data-text')),
      h('p', {}, t('set-sources')),
      h('div', { class: 'row' }, h('button', { class: 'button', type: 'button', onclick: async () => { if (await confirmBox(t('set-erase-title'), t('set-erase-text'), t('set-erase-go'))) { await attempt(() => call('erase')); go('beranda'); } } }, t('set-erase'))))) };
}
