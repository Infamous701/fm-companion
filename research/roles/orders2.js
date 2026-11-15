// Prints a role-orders file against a scan: game order with stars and our key3/pref1 score, tau, star rises.
// Usage: node --experimental-sqlite --no-warnings orders2.js <repo> <orders.json> <db>
const { DatabaseSync } = require('node:sqlite'); const fs = require('fs');
const [repo, ordersFile, dbFile] = process.argv.slice(2);
const roles = JSON.parse(fs.readFileSync(repo + '/roles/fm27.json', 'utf8')).roles.filter(r => r.phase === 'ip');
const data = JSON.parse(fs.readFileSync(ordersFile, 'utf8'));
const FIX = { 'box-to-box playmaker': 'Box-to-Box Playmaker', 'box-to-box midfielder': 'Box-to-Box Midfielder', 'half back': 'Half-Back', 'deep lying forward': 'Deep-Lying Forward', 'deep lying playmaker': 'Deep-Lying Playmaker', 'no nonsense centre-back': 'No-Nonsense Centre-Back', 'ball playing centre-back': 'Ball-Playing Centre-Back' };
for (const p of data.players.filter(p => !p.skipped)) for (const q of p.positions) for (const x of q.roles || []) x.name = FIX[x.name.toLowerCase()] || x.name;
const db = new DatabaseSync(dbFile, { readOnly: true });
const AB = { 'Channel Midfielder': 'ChM', 'Central Midfielder': 'CM', 'Channel Forward': 'ChF', 'Box-to-Box Playmaker': 'B2BP', 'Box-to-Box Midfielder': 'B2B' };
const ab = n => AB[n] || n.split(/[\s-]+/).map(w => w[0]).join('');
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const rises = [], unknown = [], ts = [];
for (const p of data.players.filter(p => !p.skipped)) {
  const a = Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(p.uid).map(r => [r.attribute, r.value]));
  const ps = Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid=?').all(p.uid).map(r => [r.position, r.rating]));
  console.log(`\n== ${p.name} (${p.uid})${Object.keys(a).length ? '' : ' NOT IN SCAN'}`);
  for (const q of p.positions) {
    if (q.no_roles) { console.log(`  ${q.pos.padEnd(3)} (${ps[q.pos]}) no roles  [${q.label}]`); continue; }
    const rs = q.roles.map(x => roles.find(y => y.name === x.name));
    q.roles.forEach((x, i) => { if (!rs[i]) unknown.push(`${p.name} ${q.pos}: ${x.name}`); else if (!rs[i].positions.includes(q.pos)) unknown.push(`${p.name} ${q.pos}: ${x.name} not listed at ${q.pos} in file`); });
    for (let k = 1; k < q.roles.length; k++) if (q.roles[k].stars > q.roles[k - 1].stars) rises.push(`${p.name} ${q.pos}: ${q.roles[k - 1].name} ${q.roles[k - 1].stars} above ${q.roles[k].name} ${q.roles[k].stars}`);
    if (rs.some(r => !r)) continue;
    const s = Object.fromEntries(rs.map(r => [r.name, (r.key.reduce((t, k) => t + 3 * a[k], 0) + r.preferable.reduce((t, k) => t + a[k], 0)) / (3 * r.key.length + r.preferable.length)]));
    const t = tau(q.roles.map(x => x.name), s); ts.push([ps[q.pos], t]);
    console.log(`  ${q.pos.padEnd(3)} (${ps[q.pos]}) ` + q.roles.map(x => `${ab(x.name)} ${x.stars}* ${s[x.name].toFixed(2)}`).join(', ') + `  tau ${t.toFixed(2)}  [${q.label}]`);
  }
}
const m = f => { const v = ts.filter(([r]) => f(r)).map(([, t]) => t); return v.length ? `${(v.reduce((x, y) => x + y) / v.length).toFixed(2)} exact ${v.filter(t => t === 1).length}/${v.length}` : 'n/a'; };
console.log(`\n== tau key3/pref1: all ${m(() => true)};  rating 20 ${m(r => r === 20)};  18-19 ${m(r => r >= 18 && r < 20)};  12-17 ${m(r => r < 18)}`);
console.log(`== stars rising down the list (${rises.length})${rises.length ? ':\n  ' + rises.join('\n  ') : ''}`);
console.log(`== role names not in the file / not at that position (${unknown.length})${unknown.length ? ':\n  ' + unknown.join('\n  ') : ''}`);
