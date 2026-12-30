// Every language has the same keys, and every key the code uses exists: node tools/check-lang.mjs
import { readFileSync, readdirSync } from 'node:fs';
const root = new URL('../', import.meta.url), read = file => readFileSync(new URL(file, root), 'utf8');
const files = readdirSync(new URL('ui/lang/', root)), all = await Promise.all(files.map(f => import(new URL(`ui/lang/${f}`, root))));
let bad = 0; const fail = text => { bad++; console.log(text); };
const gaps = text => typeof text === 'string' ? [...new Set([...text.matchAll(/\{\^?(\d)\}/g)].map(m => m[1]))].sort().join() : null;
const keys = new Set(all.flatMap(l => Object.keys(l.text)));
all.forEach((l, i) => { for (const key of keys) { if (!(key in l.text)) fail(`${files[i]}: ${key} is missing`); else { const a = gaps(l.text[key]), b = gaps(all[0].text[key]); if (a !== null && b !== null && a !== b) fail(`${files[i]}: ${key} has other gaps`); } } for (const key of Object.keys(all[0].say)) if (!l.say[key]) fail(`${files[i]}: say.${key} is missing`); });
const used = new Set();
for (const f of readdirSync(new URL('ui/js/', root))) { const code = read(`ui/js/${f}`); for (const m of code.matchAll(/\bt\('([^']+)'/g)) used.add(m[1]); for (const m of code.matchAll(/(>|\s|,|\()'([A-Z][a-z]+ [a-z][^']*)'/g)) fail(`${f}: untranslated "${m[2]}"`); }
for (const f of ['engine/src/coach.rs', 'engine/src/position.rs', 'engine/src/pgn.rs', 'core/src/lib.rs', 'core/src/store.rs', 'app/src/main.rs']) for (const m of read(f).matchAll(/"((?:why|slip|hint|over|error)-[a-z0-9-]+)[|"]/g)) used.add(m[1]);
for (const key of used) if (!keys.has(key)) fail(`${key} is used but has no text`);
const dynamic = /^(nav|level|tempo)-|^(skakmat|kena|bidak|garpu|taktik|untung|posisi)|^(mateIn\d|hangingPiece|fork|pin|skewer|discoveredAttack|deflection|trappedPiece|backRankMate|promotion|defensiveMove|attraction|endgame)$/;
for (const key of keys) if (!used.has(key) && !dynamic.test(key)) fail(`${key} is never used`);
console.log(bad ? `${bad} problems` : `${files.length} languages, ${keys.size} texts, all complete`); process.exit(bad ? 1 : 0);
