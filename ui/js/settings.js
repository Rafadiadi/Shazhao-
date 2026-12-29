import { h, call, attempt, settings, desktop, notice, confirmBox } from './base.js';
import { go } from './app.js';

export async function preferences() {
  const info = desktop ? await desktop('app_info') : null;
  const save = change => attempt(async () => Object.assign(settings, await call('settings', { settings: Object.assign(settings, change) })));
  const box = (key, label, note) => h('label', {}, h('input', { type: 'checkbox', checked: settings[key], onchange: e => save({ [key]: e.target.checked }) }), h('span', {}, label, note && h('div', { class: 'soft' }, note)));
  const check = h('button', { class: 'button', type: 'button', onclick: async () => {
    check.disabled = true; check.textContent = 'Memeriksa…';
    try { if (!await desktop('check_update')) notice('Kamu sudah memakai versi terbaru.'); } catch { notice('Tidak bisa memeriksa pembaruan. Periksa sambungan internetmu.'); }
    check.disabled = false; check.textContent = 'Periksa pembaruan';
  } }, 'Periksa pembaruan');
  return { node: h('div', {}, h('h1', {}, 'Pengaturan'),
    h('section', { class: 'form', style: 'margin-top:1.4rem' },
      h('label', { class: 'field' }, 'Namamu', h('input', { type: 'text', value: settings.name, maxlength: '40', placeholder: 'Dipakai di daftar partai', onchange: e => save({ name: e.target.value }) })),
      box('sound', 'Suara bidak'), box('showMoves', 'Tandai petak yang bisa dituju'), box('coordinates', 'Huruf dan angka di tepi papan'),
      box('saveGames', 'Simpan setiap partai sebagai berkas PGN', 'Di folder Dokumen, Shazhao. Bisa dibuka di program catur lain.'),
      desktop && h('div', { class: 'row' }, h('button', { class: 'button', type: 'button', onclick: () => attempt(() => desktop('open_games')) }, 'Buka folder partai'))),
    desktop && h('section', { class: 'form' }, h('h2', {}, 'Versi'), h('p', {}, `Shāzhāo ${info.version}`),
      h('label', {}, h('input', { type: 'checkbox', checked: info.autoUpdate, onchange: e => attempt(() => desktop('set_auto_update', { enabled: e.target.checked })) }), h('span', {}, 'Periksa pembaruan saat dibuka', h('div', { class: 'soft' }, 'Kamu selalu ditanya dulu sebelum memasang.'))),
      h('div', { class: 'row' }, check)),
    h('section', { class: 'form' }, h('h2', {}, 'Bermain jujur'), h('p', {}, 'Shāzhāo dibuat untuk belajar. Jangan memakainya selagi bermain melawan orang di Chess.com, Lichess, atau turnamen. Itu melanggar aturan mereka dan merugikan lawanmu.')),
    h('section', { class: 'form' }, h('h2', {}, 'Data dan sumber'), h('p', {}, 'Semua datamu hanya ada di komputer ini. Tidak ada akun dan tidak ada iklan.'),
      h('p', {}, 'Engine Shāzhāo ditulis sendiri dan belajar dari hasil partai manusia di basis data terbuka Lichess (CC0). Soal latihan juga dari Lichess (CC0). Gambar bidak oleh Colin M.L. Burnett (CC BY-SA 3.0). Huruf Alegreya Sans dan Ma Shan Zheng (OFL). Kode program berlisensi GPL-3.0.'),
      h('div', { class: 'row' }, h('button', { class: 'button', type: 'button', onclick: async () => { if (await confirmBox('Hapus semua data?', 'Partai, ulasan, latihan, dan perkembanganmu di app ini hilang dan tidak bisa dikembalikan. Berkas PGN di folder Dokumen tetap ada.', 'Hapus semua')) { await attempt(() => call('erase')); go('beranda'); } } }, 'Hapus semua data')))) };
}
