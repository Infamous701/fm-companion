// Out-of-possession role order: which score reproduces the order FM27 lists roles in?
// Reads oop-orders.txt, resolves uids against the scan, writes role-orders-oop.json, then tests score variants.
// Usage: DB_OOP=<scan of the same save> node --experimental-sqlite --no-warnings oop-fit.js
// (the scan used on 2026-11-14 is fm-oop.db, 341 MB, kept outside the repo)
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const path = require('path');
const dbFile = process.env.DB_OOP || 'fm-oop.db';
const db = new DatabaseSync(dbFile, { readOnly: true });
const F = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'roles', 'fm27.json'), 'utf8'));
const roles = F.roles.filter(r => r.phase === 'oop');
const byName = new Map(roles.map(r => [r.name, r]));

// --- parse and resolve -------------------------------------------------------------------------------------------
const lines = fs.readFileSync(path.join(__dirname, 'oop-orders.txt'), 'utf8').split(/\r?\n/).filter(l => l.trim() && !l.startsWith('#'));
const findUid = db.prepare(`SELECT p.person_uid uid FROM person p JOIN player pl ON pl.person_uid = p.person_uid
  JOIN contract c ON c.person_uid = p.person_uid JOIN club cl ON cl.club_uid = c.club_uid WHERE p.display_name = ? AND cl.name = 'Liverpool'`);
const nameOf = db.prepare('SELECT display_name FROM person WHERE person_uid = ?');
const findAny = db.prepare('SELECT p.person_uid uid FROM person p JOIN player pl ON pl.person_uid = p.person_uid WHERE p.display_name = ?');
const cases = [];
for (const l of lines) {
  const [u, name, pos, list] = l.split('|').map(s => s.trim());
  let uid = Number(u);
  const n = u === '?' ? null : nameOf.get(uid);
  if (!n || n.display_name !== name) {
    // Unknown or misread id: look the name up, at Liverpool first, then anywhere if unique (loanees).
    let hits = findUid.all(name);
    if (hits.length !== 1) hits = findAny.all(name);
    if (hits.length !== 1) throw new Error(`${name}: ${hits.length} players with that name`);
    if (u !== '?') console.log(`  id ${u} for ${name} did not match the scan; using ${hits[0].uid}`);
    uid = hits[0].uid;
  }
  const order = list ? list.split(';').map(s => s.trim()) : [];
  for (const r of order) if (!byName.has(r)) throw new Error(`${name} ${pos}: unknown role ${r}`);
  const offered = roles.filter(r => r.positions.includes(pos)).map(r => r.name).sort();
  if (order.length && JSON.stringify([...order].sort()) !== JSON.stringify(offered)) throw new Error(`${name} ${pos}: roles differ from the file's list`);
  cases.push({ uid, name, pos, order });
}

// role-orders-oop.json, same shape as the in-possession files
const players = [];
for (const c of cases) {
  let p = players.find(x => x.uid === c.uid);
  if (!p) players.push(p = { uid: c.uid, name: c.name, positions: [] });
  p.positions.push(c.order.length ? { pos: c.pos, phase: 'oop', roles: c.order.map(n => ({ name: n })) } : { pos: c.pos, phase: 'oop', no_roles: true });
}
fs.writeFileSync(path.join(__dirname, 'role-orders-oop.json'), JSON.stringify({ game: 'FM27', save: 'Liverpool (Test G)', collected: '2026-11-14', phase: 'oop', note: 'Order as listed on the profile Out of Possession tab; stars not recorded.', players }, null, 1) + '\n');

// --- attributes --------------------------------------------------------------------------------------------------
const attrQ = db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?');
const ratQ = db.prepare('SELECT position, rating FROM player_position WHERE person_uid = ?');
for (const c of cases) {
  c.a = Object.fromEntries(attrQ.all(c.uid).map(r => [r.attribute, r.value]));
  c.rt = Object.fromEntries(ratQ.all(c.uid).map(r => [r.position, r.rating]));
}
const listed = cases.filter(c => c.order.length);
console.log(`${listed.length} lists from ${players.length} players (${cases.length - listed.length} with no roles shown); scan ${dbFile}`);
for (const c of cases.filter(c => !c.order.length)) console.log(`  no roles: ${c.name} ${c.pos} rated ${c.rt[c.pos] ?? 'none'}`);
const shown = listed.map(c => c.rt[c.pos] ?? 0).sort((x, y) => x - y);
console.log(`  lowest rating at a position with roles shown: ${shown[0]}`);

// --- scoring variants --------------------------------------------------------------------------------------------
const sum = (a, xs) => xs.reduce((t, x) => { if (a[x] === undefined) throw new Error('no attribute ' + x); return t + a[x]; }, 0);
const avg = (k, p) => (a, r) => (k * sum(a, r.key) + p * sum(a, r.preferable)) / (k * r.key.length + p * r.preferable.length);
const tot = (k, p) => (a, r) => k * sum(a, r.key) + p * sum(a, r.preferable);
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
function evaluate(f, set) {
  let t = 0, exact = 0, wrong = 0;
  for (const c of set) {
    const s = Object.fromEntries(c.order.map(n => [n, f(c.a, byName.get(n))]));
    const x = tau(c.order, s); t += x; if (x === 1) exact++;
    for (let i = 0; i < c.order.length; i++) for (let j = i + 1; j < c.order.length; j++) if (s[c.order[i]] < s[c.order[j]]) wrong++;
  }
  return { tau: t / set.length, exact, wrong };
}
const show = (label, r, n) => console.log(`  ${label.padEnd(44)} tau ${r.tau.toFixed(3)}  exact ${String(r.exact).padStart(3)}/${n}  wrong pairs ${r.wrong}`);

console.log('\nVariants on all lists:');
show('in-possession formula (avg, key 3, pref 1)', evaluate(avg(3, 1), listed), listed.length);
show('key only (avg)', evaluate(avg(1, 0), listed), listed.length);
show('all highlighted equal (avg)', evaluate(avg(1, 1), listed), listed.length);
show('sum, key 3, pref 1 (not averaged)', evaluate(tot(3, 1), listed), listed.length);
let best = null;
for (let p = 0; p <= 3.0001; p += 0.05) { const r = evaluate(avg(3, p), listed); if (!best || r.tau > best.r.tau + 1e-9) best = { p, r }; }
show(`best preferable weight with key 3: ${best.p.toFixed(2)}`, best.r, listed.length);

// Cross-check: fit the preferable weight on half the players, test on the other half (both ways).
const uids = [...new Set(listed.map(c => c.uid))];
const halves = [listed.filter(c => uids.indexOf(c.uid) % 2 === 0), listed.filter(c => uids.indexOf(c.uid) % 2 === 1)];
console.log('\nHalf and half (by player):');
for (const [fit, test] of [[halves[0], halves[1]], [halves[1], halves[0]]]) {
  let b = null;
  for (let p = 0; p <= 3.0001; p += 0.05) { const r = evaluate(avg(3, p), fit); if (!b || r.tau > b.r.tau + 1e-9) b = { p, r }; }
  const held = evaluate(avg(3, b.p), test), base = evaluate(avg(3, 1), test);
  console.log(`  fitted pref ${b.p.toFixed(2)} on ${fit.length} lists; held out ${test.length}: tau ${held.tau.toFixed(3)} (in-possession weights ${base.tau.toFixed(3)})`);
}

// Per position: where does the in-possession formula miss?
console.log('\nBy position (in-possession formula):');
for (const pos of [...new Set(listed.map(c => c.pos))]) { const set = listed.filter(c => c.pos === pos); show(pos, evaluate(avg(3, 1), set), set.length); }

// --- moves_to: does a role also count the player's rating at the position it moves into out of possession? ---
// score = attribute average (key 3, preferable p) + c * (max(rating here, rating at dest) - 20); greedy search over
// one destination per role (or none), then c and p; checked by fitting on half the players and testing the other half.
const POS = ['GK', 'DL', 'DC', 'DR', 'WBL', 'WBR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST'];
const MIRROR = { DL: 'DR', DR: 'DL', WBL: 'WBR', WBR: 'WBL', ML: 'MR', MR: 'ML', AML: 'AMR', AMR: 'AML' };
// A destination is written for the right side; on the left the mirror is used (a Wide Outlet Winger at AML moves to ML, not MR).
const side = (pos, dest) => (pos.endsWith('L') && MIRROR[dest] && dest.endsWith('R')) ? MIRROR[dest] : dest;
function famScore(p, c, dest) {
  return (a, r, cs) => {
    const base = avg(3, p)(a, r);
    if (!c) return base;
    const here = cs.rt[cs.pos] ?? 1;
    const d = dest[r.name] ? (cs.rt[side(cs.pos, dest[r.name])] ?? 1) : 1;
    return base + c * (Math.max(here, d) - 20);
  };
}
function evaluate2(f, set) {
  let t = 0, exact = 0;
  for (const cs of set) {
    const s = Object.fromEntries(cs.order.map(n => [n, f(cs.a, byName.get(n), cs)]));
    const x = tau(cs.order, s); t += x; if (x === 1) exact++;
  }
  return { tau: t / set.length, exact };
}
function fitDest(set, p, c) {
  const dest = {};
  let cur = evaluate2(famScore(p, c, dest), set).tau;
  for (let round = 0; round < 3; round++) {
    let changed = false;
    for (const r of roles) {
      let bestD = dest[r.name], bestT = cur;
      for (const d of [undefined, ...POS]) {
        if (d === dest[r.name]) continue;
        const trial = { ...dest, [r.name]: d };
        const t = evaluate2(famScore(p, c, trial), set).tau;
        if (t > bestT + 1e-9) { bestT = t; bestD = d; }
      }
      if (bestD !== dest[r.name]) { dest[r.name] = bestD; cur = bestT; changed = true; }
    }
    if (!changed) break;
  }
  return { dest, tau: cur };
}
console.log('\nmoves_to search (familiarity c per point, preferable p):');
for (const p of [0, 0.5, 1]) for (const c of [0.12, 0.25, 0.5]) {
  const all = fitDest(listed, p, c);
  const h = [fitDest(halves[0], p, c), fitDest(halves[1], p, c)];
  const held = [evaluate2(famScore(p, c, h[0].dest), halves[1]).tau, evaluate2(famScore(p, c, h[1].dest), halves[0]).tau];
  console.log(`  p ${p} c ${c}: all tau ${all.tau.toFixed(3)}; held out ${held.map(x => x.toFixed(3)).join(' / ')}`);
}
const final = fitDest(listed, 0, 0.25);
console.log('\nDestinations (p 0, c 0.25, all lists):');
for (const [k, v] of Object.entries(final.dest)) if (v) console.log(`  ${k} -> ${v}`);
