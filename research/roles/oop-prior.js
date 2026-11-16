// Out-of-possession role order: how much of it is a fixed preference per role, independent of the player?
// Reads role-orders-oop.json (written by oop-fit.js, uids resolved) and the scan of the same save (DB_OOP).
// Every result is held out: leave one player out, fit on the other players, score the left-out player's lists.
// Usage: DB_OOP=<scan> node --experimental-sqlite --no-warnings oop-prior.js
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const path = require('path');
const db = new DatabaseSync(process.env.DB_OOP || 'fm-oop.db', { readOnly: true });
const F = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'roles', 'fm27.json'), 'utf8'));
const byName = new Map(F.roles.filter(r => r.phase === 'oop').map(r => [r.name, r]));
const O = JSON.parse(fs.readFileSync(path.join(__dirname, 'role-orders-oop.json'), 'utf8'));

const attrQ = db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?');
const ratQ = db.prepare('SELECT position, rating FROM player_position WHERE person_uid = ?');
const cases = [];
for (const p of O.players) {
  const a = Object.fromEntries(attrQ.all(p.uid).map(r => [r.attribute, r.value]));
  const rt = Object.fromEntries(ratQ.all(p.uid).map(r => [r.position, r.rating]));
  for (const x of p.positions) if (x.roles) cases.push({ uid: p.uid, name: p.name, pos: x.pos, order: x.roles.map(r => r.name), a, rt });
}
const uids = [...new Set(cases.map(c => c.uid))];

const mean = (a, xs) => xs.reduce((t, x) => t + a[x], 0) / xs.length;
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const score = (c, f) => tau(c.order, Object.fromEntries(c.order.map(n => [n, f(c, byName.get(n))])));
const avgTau = (set, f) => set.reduce((t, c) => t + score(c, f), 0) / set.length;

// Feature: key-attribute average (the best rule so far).
const key = (c, r) => mean(c.a, r.key);

// Per-role offsets (in attribute points) fitted by coordinate search on a training set, added to a base score.
function fitOffsets(train, base) {
  const off = Object.fromEntries([...byName.keys()].map(n => [n, 0]));
  const f = (c, r) => base(c, r) + off[r.name];
  let cur = avgTau(train, f);
  const steps = [];
  for (let s = -6; s <= 6.0001; s += 0.25) steps.push(+s.toFixed(2));
  for (let round = 0; round < 4; round++) {
    let changed = false;
    for (const n of byName.keys()) {
      if (!train.some(c => c.order.includes(n))) continue;
      const keep = off[n]; let bestV = keep, bestT = cur;
      for (const v of steps) { off[n] = v; const t = avgTau(train, f); if (t > bestT + 1e-9) { bestT = t; bestV = v; } }
      off[n] = bestV; if (bestV !== keep) { cur = bestT; changed = true; }
    }
    if (!changed) break;
  }
  return off;
}

// Leave one player out.
function heldOut(label, makeScorer) {
  let t = 0, n = 0, exact = 0; const byPos = {};
  for (const u of uids) {
    const train = cases.filter(c => c.uid !== u), test = cases.filter(c => c.uid === u);
    const f = makeScorer(train);
    for (const c of test) { const x = score(c, f); t += x; n++; if (x === 1) exact++; (byPos[c.pos] = byPos[c.pos] || []).push(x); }
  }
  console.log(`  ${label.padEnd(52)} tau ${(t / n).toFixed(3)}  exact ${exact}/${n}`);
  return byPos;
}

console.log(`${cases.length} lists from ${uids.length} players; every figure below is leave-one-player-out\n`);

// 1. Key-attribute average (nothing fitted, so held out = in sample).
const k = heldOut('key-attribute average', () => key);

// 2. Fixed role order only: each role's mean relative rank (0 = first, 1 = last) in the other players' lists.
function rankPrior(train) {
  const acc = {};
  for (const c of train) c.order.forEach((n, i) => { (acc[n] = acc[n] || []).push(i / (c.order.length - 1)); });
  const pr = Object.fromEntries(Object.entries(acc).map(([n, v]) => [n, v.reduce((x, y) => x + y) / v.length]));
  return (c, r) => -(pr[r.name] ?? 0.5);
}
const p = heldOut('fixed role order only (no attributes)', rankPrior);

// 3. Key average plus a per-role offset.
const ko = heldOut('key average + per-role offset', train => { const off = fitOffsets(train, key); return (c, r) => key(c, r) + off[r.name]; });

// 4. Key average plus the fixed order, scaled; the scale fitted on the training players.
heldOut('key average + fixed order x w (w fitted)', train => {
  const pr = rankPrior(train); let bw = 0, bt = -2;
  for (let w = 0; w <= 20.0001; w += 0.5) { const t = avgTau(train, (c, r) => key(c, r) + w * pr(c, r)); if (t > bt + 1e-9) { bt = t; bw = w; } }
  return (c, r) => key(c, r) + bw * pr(c, r);
});

console.log('\nBy position (held out): key average | fixed order | key + offset');
for (const pos of Object.keys(k)) {
  const m = xs => (xs.reduce((a, b) => a + b, 0) / xs.length).toFixed(2).padStart(5);
  console.log(`  ${pos.padEnd(4)} n ${String(k[pos].length).padStart(2)}   ${m(k[pos])} | ${m(p[pos])} | ${m(ko[pos])}`);
}

// The offsets fitted on everyone, for reading (not a held-out figure).
const all = fitOffsets(cases, key);
console.log('\nPer-role offsets fitted on all lists (attribute points added to the key average):');
for (const [n, v] of Object.entries(all).filter(([n]) => cases.some(c => c.order.includes(n))).sort((a, b) => b[1] - a[1])) {
  const r = byName.get(n);
  console.log(`  ${v.toFixed(2).padStart(6)}  ${n.padEnd(40)} key ${r.key.length} pref ${r.preferable.length}`);
}

// 5. One offset per role type (the modifier word in the name, shared across positions): far fewer numbers.
const BASE = new Set(['Goalkeeper', 'Centre-Back', 'Full-Back', 'Wing-Back', 'Defensive Midfielder', 'Central Midfielder', 'Wide Midfielder', 'Attacking Midfielder', 'Winger', 'Centre Forward']);
function family(n) {
  if (BASE.has(n)) return 'plain';
  if (n === 'Wide Centre-Back') return 'plain wide';
  if (/Outlet/.test(n)) return 'outlet';
  const w = n.split(' ')[0];
  return w === 'Wide' ? 'wide covering' : w.toLowerCase();
}
const fams = [...new Set([...byName.keys()].map(family))];
function fitFamily(train) {
  const off = Object.fromEntries(fams.map(f => [f, 0]));
  const f = (c, r) => key(c, r) + off[family(r.name)];
  let cur = avgTau(train, f);
  for (let round = 0; round < 4; round++) {
    let changed = false;
    for (const fm of fams) {
      const keep = off[fm]; let bv = keep, bt = cur;
      for (let v = -4; v <= 4.0001; v += 0.25) { off[fm] = v; const t = avgTau(train, f); if (t > bt + 1e-9) { bt = t; bv = v; } }
      off[fm] = bv; if (bv !== keep) { cur = bt; changed = true; }
    }
    if (!changed) break;
  }
  return off;
}
console.log(`\nRole types (${fams.length}): ${fams.join(', ')}`);
const kf = heldOut('key average + one offset per role type', train => { const off = fitFamily(train); return (c, r) => key(c, r) + off[family(r.name)]; });
const allF = fitFamily(cases);
console.log('  offsets fitted on all lists: ' + Object.entries(allF).sort((a, b) => b[1] - a[1]).map(([f, v]) => `${f} ${v}`).join(', '));
console.log('  by position (held out): ' + Object.entries(kf).map(([p, xs]) => `${p} ${(xs.reduce((a, b) => a + b, 0) / xs.length).toFixed(2)}`).join(', '));

// 6. The smallest versions: only the outlet offset, then outlet and holding (each fitted held out on a 0.25 grid).
function fitSome(names) {
  return train => {
    let best = null;
    const grid = []; for (let v = -3; v <= 3.0001; v += 0.25) grid.push(+v.toFixed(2));
    const combos = names.length === 1 ? grid.map(v => [v]) : grid.flatMap(a => grid.map(b => [a, b]));
    for (const vs of combos) {
      const off = Object.fromEntries(names.map((n, i) => [n, vs[i]]));
      const t = avgTau(train, (c, r) => key(c, r) + (off[family(r.name)] ?? 0));
      if (!best || t > best.t + 1e-9) best = { t, off };
    }
    return (c, r) => key(c, r) + (best.off[family(r.name)] ?? 0);
  };
}
heldOut('key average + outlet offset only', fitSome(['outlet']));
heldOut('key average + outlet and holding offsets', fitSome(['outlet', 'holding']));
