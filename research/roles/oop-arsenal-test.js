// Held-out check of the out-of-possession scoring rules: fit on the Liverpool lists (oop-orders.txt, scan DB_OOP),
// score the Arsenal lists (oop-orders-arsenal.txt, scan DB_OOP2), which no rule was fitted to.
// Usage: DB_OOP=<Liverpool scan> DB_OOP2=<Arsenal scan> node --experimental-sqlite --no-warnings oop-arsenal-test.js
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs'); const path = require('path');
const F = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'roles', 'fm27.json'), 'utf8'));
const byName = new Map(F.roles.filter(r => r.phase === 'oop').map(r => [r.name, r]));

function load(file, dbFile) {
  const db = new DatabaseSync(dbFile, { readOnly: true });
  const attrQ = db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?');
  const nameQ = db.prepare('SELECT display_name FROM person WHERE person_uid = ?');
  const byNameQ = db.prepare('SELECT p.person_uid uid FROM person p JOIN player pl ON pl.person_uid = p.person_uid WHERE p.display_name = ?');
  const out = [];
  for (const l of fs.readFileSync(path.join(__dirname, file), 'utf8').split(/\r?\n/)) {
    if (!l.trim() || l.startsWith('#')) continue;
    const [u, name, pos, list] = l.split('|').map(s => s.trim());
    let uid = Number(u);
    if (u === '?' || nameQ.get(uid)?.display_name !== name) {
      const hits = byNameQ.all(name);
      if (hits.length !== 1) throw new Error(`${file}: ${name}: ${hits.length} players with that name`);
      uid = hits[0].uid;
    }
    const order = list ? list.split(';').map(s => s.trim()) : [];
    if (!order.length) continue;
    const offered = [...byName.values()].filter(r => r.positions.includes(pos)).map(r => r.name).sort();
    if (JSON.stringify([...order].sort()) !== JSON.stringify(offered)) throw new Error(`${file}: ${name} ${pos}: roles differ from the file's list`);
    const a = Object.fromEntries(attrQ.all(uid).map(r => [r.attribute, r.value]));
    out.push({ uid, name, pos, order, a });
  }
  return out;
}
const liv = load('oop-orders.txt', process.env.DB_OOP || 'fm-oop.db');
const ars = load('oop-orders-arsenal.txt', process.env.DB_OOP2 || 'fm-oop2.db');

const mean = (a, xs) => xs.reduce((t, x) => t + a[x], 0) / xs.length;
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const one = (c, f) => tau(c.order, Object.fromEntries(c.order.map(n => [n, f(c, byName.get(n))])));
const avgTau = (set, f) => set.reduce((t, c) => t + one(c, f), 0) / set.length;
const exact = (set, f) => set.filter(c => one(c, f) === 1).length;

const BASE = new Set(['Goalkeeper', 'Centre-Back', 'Full-Back', 'Wing-Back', 'Defensive Midfielder', 'Central Midfielder', 'Wide Midfielder', 'Attacking Midfielder', 'Winger', 'Centre Forward']);
const family = n => BASE.has(n) ? 'plain' : n === 'Wide Centre-Back' ? 'plain wide' : /Outlet/.test(n) ? 'outlet' : (n.split(' ')[0] === 'Wide' ? 'wide covering' : n.split(' ')[0].toLowerCase());

const key = (c, r) => mean(c.a, r.key);
const ipShape = (c, r) => (3 * r.key.reduce((t, k) => t + c.a[k], 0) + r.preferable.reduce((t, k) => t + c.a[k], 0)) / (3 * r.key.length + r.preferable.length);

function fitOffsets(train, groupOf, groups) {
  const off = Object.fromEntries(groups.map(g => [g, 0]));
  const f = (c, r) => key(c, r) + off[groupOf(r.name)];
  let cur = avgTau(train, f);
  for (let round = 0; round < 4; round++) {
    let changed = false;
    for (const g of groups) {
      const keep = off[g]; let bv = keep, bt = cur;
      for (let v = -4; v <= 4.0001; v += 0.25) { off[g] = +v.toFixed(2); const t = avgTau(train, f); if (t > bt + 1e-9) { bt = t; bv = off[g]; } }
      off[g] = bv; if (bv !== keep) { cur = bt; changed = true; }
    }
    if (!changed) break;
  }
  return off;
}
const roleNames = [...byName.keys()];
const fams = [...new Set(roleNames.map(family))];
const famOff = fitOffsets(liv, family, fams);
const roleOff = fitOffsets(liv, n => n, roleNames);
const two = { outlet: -0.75, holding: 0.5 };

const rules = [
  ['in-possession shape (key 3, preferable 1)', ipShape],
  ['key average', key],
  ['key + outlet -0.75, holding +0.5 (chosen on Liverpool)', (c, r) => key(c, r) + (two[family(r.name)] || 0)],
  ['key + outlet -0.75 only', (c, r) => key(c, r) + (family(r.name) === 'outlet' ? -0.75 : 0)],
  ['key + one offset per role type (fitted on Liverpool)', (c, r) => key(c, r) + famOff[family(r.name)]],
  ['key + one offset per role (fitted on Liverpool)', (c, r) => key(c, r) + roleOff[r.name]],
];
console.log(`Liverpool ${liv.length} lists (fitting), Arsenal ${ars.length} lists (never fitted)\n`);
console.log('rule'.padEnd(58) + 'Liverpool    Arsenal');
for (const [label, f] of rules) {
  console.log(`  ${label.padEnd(56)} ${avgTau(liv, f).toFixed(3)} ${String(exact(liv, f)).padStart(3)}/${liv.length}   ${avgTau(ars, f).toFixed(3)} ${String(exact(ars, f)).padStart(3)}/${ars.length}`);
}
console.log('\nArsenal by position: key | key + outlet/holding | role types | per role');
for (const pos of [...new Set(ars.map(c => c.pos))]) {
  const s = ars.filter(c => c.pos === pos);
  const m = f => avgTau(s, f).toFixed(2).padStart(5);
  console.log(`  ${pos.padEnd(4)} n ${String(s.length).padStart(2)}  ${m(rules[1][1])} | ${m(rules[2][1])} | ${m(rules[4][1])} | ${m(rules[5][1])}`);
}
console.log('\nRole-type offsets fitted on Liverpool: ' + Object.entries(famOff).filter(([, v]) => v).map(([k, v]) => `${k} ${v}`).join(', '));

// Both clubs together, for the record (in sample).
const both = [...liv, ...ars];
const famBoth = fitOffsets(both, family, fams);
console.log('Role-type offsets fitted on both clubs: ' + Object.entries(famBoth).filter(([, v]) => v).map(([k, v]) => `${k} ${v}`).join(', ')
  + `  (tau ${avgTau(both, (c, r) => key(c, r) + famBoth[family(r.name)]).toFixed(3)} on ${both.length} lists)`);

// The same rules on the raw 0-100 attributes (RAW = fm-cli raw-attributes CSV from the same in-game moment).
if (process.env.RAW) {
  const lines = fs.readFileSync(process.env.RAW, 'utf8').split(/\r?\n/);
  const head = lines[0].split(',');
  const raw = new Map();
  for (const l of lines.slice(1)) { if (!l) continue; const v = l.split(','); raw.set(Number(v[0]), v); }
  const missing = new Set();
  for (const c of both) {
    const v = raw.get(c.uid); if (!v) throw new Error('no raw row for ' + c.name);
    c.a = Object.fromEntries(Object.keys(c.a).map(k => { const i = head.indexOf(k); if (i < 0) { missing.add(k); return [k, c.a[k] * 5]; } return [k, Number(v[i])]; }));
  }
  const used = new Set([...byName.values()].flatMap(r => [...r.key, ...r.preferable]));
  const miss = [...missing].filter(k => used.has(k));
  console.log(`\nRaw 0-100 attributes${miss.length ? ' (no raw column, x5 used: ' + miss.join(', ') + ')' : ''}:`);
  const famOffR = fitOffsets(liv, family, fams);
  const rulesR = [
    ['key average', key],
    ['key + outlet only (offset x5 = -3.75)', (c, r) => key(c, r) + (family(r.name) === 'outlet' ? -3.75 : 0)],
  ];
  // offsets on the raw scale: refit (grid is in raw points / 5 steps, so scale the search)
  const fitRaw = (train) => { const off = Object.fromEntries(fams.map(g => [g, 0])); const f = (c, r) => key(c, r) + off[family(r.name)]; let cur = avgTau(train, f);
    for (let round = 0; round < 4; round++) { let ch = false; for (const g of fams) { const keep = off[g]; let bv = keep, bt = cur; for (let v = -20; v <= 20; v += 1) { off[g] = v; const t = avgTau(train, f); if (t > bt + 1e-9) { bt = t; bv = v; } } off[g] = bv; if (bv !== keep) { cur = bt; ch = true; } } if (!ch) break; }
    return off; };
  const fr = fitRaw(liv);
  rulesR.push(['key + one offset per role type (fitted on Liverpool)', (c, r) => key(c, r) + fr[family(r.name)]]);
  for (const [label, f] of rulesR) console.log(`  ${label.padEnd(56)} ${avgTau(liv, f).toFixed(3)} ${String(exact(liv, f)).padStart(3)}/${liv.length}   ${avgTau(ars, f).toFixed(3)} ${String(exact(ars, f)).padStart(3)}/${ars.length}`);
  console.log('  raw offsets fitted on Liverpool: ' + Object.entries(fr).filter(([, v]) => v).map(([k, v]) => `${k} ${v}`).join(', '));
  console.log('  Arsenal by position, raw key average: ' + [...new Set(ars.map(c => c.pos))].map(p => `${p} ${avgTau(ars.filter(c => c.pos === p), key).toFixed(2)}`).join(', '));
}
