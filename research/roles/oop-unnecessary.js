// Out-of-possession centre-back and goalkeeper lists: do "unnecessary" penalties (as in possession) explain the order?
// The game does not highlight unnecessary attributes and the FM26 article lists none out of possession, so the
// candidates are searched: greedy, one (role, attribute) penalty at a time, chosen on the training players only and
// scored on the left-out player (leave one player out).
// Usage: DB_OOP=<scan> node --experimental-sqlite --no-warnings oop-unnecessary.js
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs'); const path = require('path');
const db = new DatabaseSync(process.env.DB_OOP || 'fm-oop.db', { readOnly: true });
const F = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'roles', 'fm27.json'), 'utf8'));
const byName = new Map(F.roles.filter(r => r.phase === 'oop').map(r => [r.name, r]));
const O = JSON.parse(fs.readFileSync(path.join(__dirname, 'role-orders-oop.json'), 'utf8'));
const attrQ = db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?');
const POSS = (process.env.POS || 'DC,GK').split(',');
const cases = [];
for (const p of O.players) {
  const a = Object.fromEntries(attrQ.all(p.uid).map(r => [r.attribute, r.value]));
  for (const x of p.positions) if (x.roles && POSS.includes(x.pos)) cases.push({ uid: p.uid, pos: x.pos, order: x.roles.map(r => r.name), a });
}
const attrs = Object.keys(cases[0].a).filter(k => cases.every(c => typeof c.a[k] === 'number'));
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const W = Number(process.env.W || 1.5);
// key average, minus W per unnecessary attribute, over the key count (the in-possession shape with key 1).
const scoreFn = un => (c, r) => (r.key.reduce((t, k) => t + c.a[k], 0) - W * (un[r.name] || []).reduce((t, k) => t + c.a[k], 0)) / r.key.length;
const avgTau = (set, f) => set.reduce((t, c) => t + tau(c.order, Object.fromEntries(c.order.map(n => [n, f(c, byName.get(n))]))), 0) / set.length;
const rolesHere = [...new Set(cases.flatMap(c => c.order))];
function fit(train, maxAdd = 4) {
  const un = {}; let cur = avgTau(train, scoreFn(un));
  for (let step = 0; step < maxAdd; step++) {
    let best = null;
    for (const r of rolesHere) for (const k of attrs) {
      if (byName.get(r).key.includes(k) || (un[r] || []).includes(k)) continue;
      const trial = { ...un, [r]: [...(un[r] || []), k] };
      const t = avgTau(train, scoreFn(trial));
      if (t > cur + 0.01 && (!best || t > best.t)) best = { t, r, k };
    }
    if (!best) break;
    un[best.r] = [...(un[best.r] || []), best.k]; cur = best.t;
  }
  return un;
}
const uids = [...new Set(cases.map(c => c.uid))];
const base = avgTau(cases, scoreFn({}));
let t = 0, n = 0; const picks = {};
for (const u of uids) {
  const train = cases.filter(c => c.uid !== u), test = cases.filter(c => c.uid === u);
  if (!test.length) continue;
  const un = fit(train);
  for (const [r, ks] of Object.entries(un)) for (const k of ks) picks[`${r}: ${k}`] = (picks[`${r}: ${k}`] || 0) + 1;
  for (const c of test) { t += avgTau([c], scoreFn(un)); n++; }
}
console.log(`${cases.length} lists at ${POSS.join(', ')} from ${uids.length} players; penalty weight ${W}`);
console.log(`  key average, no penalties:          tau ${base.toFixed(3)}`);
console.log(`  with searched penalties, held out:  tau ${(t / n).toFixed(3)}`);
const all = fit(cases);
console.log(`  fitted on all lists (in sample ${avgTau(cases, scoreFn(all)).toFixed(3)}): ${JSON.stringify(all)}`);
console.log(`  how often each penalty was picked across the ${uids.length} folds: ` + Object.entries(picks).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${v}`).join('; '));
