// Liverpool save: checks role-orders-liverpool.json against fm-liverpool.db.
// Usage: node --experimental-sqlite --no-warnings liverpool-test.js <repo> <orders.json> <db>
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const path = require('path');
const [repo, ordersFile, dbFile] = process.argv.slice(2);
const roles = JSON.parse(fs.readFileSync(path.join(repo, 'roles', 'fm27.json'), 'utf8')).roles.filter(r => r.phase === 'ip');
const data = JSON.parse(fs.readFileSync(ordersFile, 'utf8'));
const db = new DatabaseSync(dbFile, { readOnly: true });
const A = { 'Wide Forward': 'WF', 'Inside Forward': 'IF', 'Inside Winger': 'IW', 'Winger': 'W', 'Playmaking Winger': 'PW', 'Wide Midfielder': 'WM' };
const attrsOf = uid => Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?').all(uid).map(r => [r.attribute, r.value]));
const posOf = uid => Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid = ?').all(uid).map(r => [r.position, r.rating]));
const wavg = (a, r, wk, wp) => (r.key.reduce((t, k) => t + wk * a[k], 0) + r.preferable.reduce((t, k) => t + wp * a[k], 0)) / (wk * r.key.length + wp * r.preferable.length);
function tau(order, score) {
  let c = 0, d = 0;
  for (let i = 0; i < order.length; i++) for (let j = i + 1; j < order.length; j++) { const x = score[order[i]] - score[order[j]]; if (x > 0) c++; else if (x < 0) d++; }
  return (c - d) / (order.length * (order.length - 1) / 2);
}

// 1. Attribute check: Burrowes as shown in liverpool-2000414242-AML.png (game 2026-07-14, scan 2026-07-13).
const shot = { crossing: 8, dribbling: 11, finishing: 13, first_touch: 10, heading: 5, long_shots: 9, marking: 4, passing: 9, tackling: 7, technique: 11,
  corners: 4, free_kicks: 6, long_throws: 3, penalty_taking: 9, aggression: 6, anticipation: 10, bravery: 7, composure: 10, concentration: 7, decisions: 7,
  determination: 4, flair: 13, leadership: 7, off_the_ball: 10, positioning: 6, teamwork: 8, vision: 8, work_rate: 12, acceleration: 15, agility: 14,
  balance: 10, jumping_reach: 5, natural_fitness: 10, pace: 15, stamina: 10, strength: 6 };
const b = attrsOf(2000414242);
const bad = Object.entries(shot).filter(([k, v]) => b[k] !== v).map(([k, v]) => `${k} shot ${v} db ${b[k]}`);
console.log(`== Burrowes attributes, screenshot vs scan: ${Object.keys(shot).length - bad.length} of ${Object.keys(shot).length} equal${bad.length ? '; ' + bad.join(', ') : ''}`);

// 2. Stars against order, and scores against order.
const F = { 'key3 pref1': (a, r) => wavg(a, r, 3, 1), 'key2 pref1': (a, r) => wavg(a, r, 2, 1), 'key1 pref1': (a, r) => wavg(a, r, 1, 1) };
const totals = {}, starRises = [], lists = {};
for (const p of data.players) {
  const a = attrsOf(p.uid), ps = posOf(p.uid);
  console.log(`\n== ${p.name} (vers ${a.versatility}, feet L${a.left_foot}/R${a.right_foot})`);
  for (const q of p.positions) {
    if (q.no_roles) { console.log(`  ${q.pos.padEnd(3)} (${ps[q.pos]}) no roles`); continue; }
    const order = q.roles.map(r => r.name);
    lists[`${p.uid}:${q.pos}`] = order;
    for (let k = 1; k < q.roles.length; k++) if (q.roles[k].stars > q.roles[k - 1].stars) starRises.push(`${p.name} ${q.pos}: ${A[q.roles[k - 1].name]} ${q.roles[k - 1].stars} above ${A[q.roles[k].name]} ${q.roles[k].stars}`);
    const rs = order.map(n => roles.find(x => x.name === n));
    const ts = Object.entries(F).map(([n, f]) => { const s = Object.fromEntries(rs.map(r => [r.name, f(a, r)])); const t = tau(order, s); (totals[n] ||= []).push(t); return [n, t, s]; });
    const s3 = ts[0][2];
    console.log(`  ${q.pos.padEnd(3)} (${ps[q.pos]}) ` + q.roles.map(r => `${A[r.name]} ${r.stars}* ${s3[r.name].toFixed(2)}`).join(', ') + `   tau k3 ${ts[0][1].toFixed(2)}`);
  }
}
console.log('\n== Mean tau, Liverpool cases');
for (const [n, ts] of Object.entries(totals)) console.log(`  ${n.padEnd(11)} ${(ts.reduce((x, y) => x + y) / ts.length).toFixed(2)}  exact ${ts.filter(t => t === 1).length}/${ts.length}`);
console.log(`\n== Stars rising down the list (${starRises.length}):\n  ` + starRises.join('\n  '));

// 3. Versatility: is the order the same on both sides?
console.log('\n== Same order on both sides?');
for (const p of data.players) {
  const a = attrsOf(p.uid);
  const cmp = (l, r) => { const x = lists[`${p.uid}:${l}`], y = lists[`${p.uid}:${r}`]; if (!x || !y) return `${l}/${r} n/a`; return `${l}/${r} ${JSON.stringify(x) === JSON.stringify(y) ? 'same' : 'DIFF tau ' + tau(x, Object.fromEntries(y.map((n, i) => [n, -i]))).toFixed(2)}`; };
  console.log(`  vers ${String(a.versatility).padStart(2)}  ${p.name.padEnd(20)} ${cmp('AML', 'AMR').padEnd(18)} ${cmp('ML', 'MR')}`);
}
