// Hypothesis: a role's familiarity = max(rating at the listed position, rating at the position the role moves into in possession).
// score = key3/pref1 attribute average + c * (familiarity - 20). Greedy search over one destination per role (or none), then c.
// Usage: node --experimental-sqlite --no-warnings dest-fit.js <repo> <db> <orders.json>...   (DB_AVELEY=<db> also checks the Aveley cases from order-test.js)
const { DatabaseSync } = require('node:sqlite'); const fs = require('fs');
const [repo, dbFile, ...files] = process.argv.slice(2);
const roles = JSON.parse(fs.readFileSync(repo + '/roles/fm27.json', 'utf8')).roles.filter(r => r.phase === 'ip');
const FIX = { 'box-to-box playmaker': 'Box-to-Box Playmaker', 'box-to-box midfielder': 'Box-to-Box Midfielder', 'half back': 'Half-Back' };
const POS = ['GK', 'DL', 'DC', 'DR', 'WBL', 'WBR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST'];
const side = (pos, d) => { // keep the side: a left role moving "wide" stays left
  const L = pos.endsWith('L'), R = pos.endsWith('R');
  const map = { WIDE_D: L ? 'DL' : 'DR', WIDE_WB: L ? 'WBL' : 'WBR', WIDE_M: L ? 'ML' : 'MR', WIDE_AM: L ? 'AML' : 'AMR' };
  return (L || R) ? (map[d] || d) : d;
};
const DESTS = [null, 'DC', 'DM', 'MC', 'AMC', 'ST', 'WIDE_D', 'WIDE_WB', 'WIDE_M', 'WIDE_AM'];

function load(db, cases) {
  const attrs = uid => Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(uid).map(r => [r.attribute, r.value]));
  const rat = uid => Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid=?').all(uid).map(r => [r.position, r.rating]));
  return cases.map(c => {
    const a = attrs(c.uid), rt = rat(c.uid);
    const base = Object.fromEntries(c.order.map(n => { const r = roles.find(y => y.name === n); if (!r) throw new Error(n);
      return [n, (r.key.reduce((t, k) => t + 3 * a[k], 0) + r.preferable.reduce((t, k) => t + a[k], 0)) / (3 * r.key.length + r.preferable.length)]; }));
    return { ...c, base, rt };
  });
}
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const fam = (k, n, dest) => { const own = k.rt[k.pos] ?? 1; const d = dest[n]; return d ? Math.max(own, k.rt[side(k.pos, d)] ?? 1) : own; };
const evalAll = (cs, dest, c) => { const ts = cs.map(k => tau(k.order, Object.fromEntries(k.order.map(n => [n, k.base[n] + c * (fam(k, n, dest) - 20)])))); return { m: ts.reduce((x, y) => x + y) / ts.length, e: ts.filter(t => t === 1).length, ts }; };

const cases = [];
for (const f of files) for (const p of JSON.parse(fs.readFileSync(f, 'utf8')).players) for (const q of p.positions) if (!q.no_roles)
  cases.push({ who: `${p.name} ${q.pos}`, uid: p.uid, pos: q.pos, order: q.roles.map(x => FIX[x.name.toLowerCase()] || x.name) });
const cs = load(new DatabaseSync(dbFile, { readOnly: true }), cases);
const names = [...new Set(cs.flatMap(k => k.order))];
const CS = [0.01, 0.02, 0.03, 0.05, 0.08, 0.12];
console.log(`${cs.length} cases, ${names.length} roles`);
console.log(`attributes only:              mean tau ${evalAll(cs, {}, 0).m.toFixed(3)} exact ${evalAll(cs, {}, 0).e}`);
for (const c of CS) { const r = evalAll(cs, {}, c); console.log(`same penalty, no destinations, c ${c}: mean ${r.m.toFixed(3)} exact ${r.e}`); }

let dest = {}, c = 0.05, best = evalAll(cs, dest, c);
for (let round = 0; round < 3; round++) {
  for (const n of names) for (const d of DESTS) { const t = { ...dest, [n]: d }; const r = evalAll(cs, t, c); if (r.m > best.m + 1e-9) { best = r; dest = t; } }
  for (const x of CS) { const r = evalAll(cs, dest, x); if (r.m > best.m + 1e-9) { best = r; c = x; } }
}
console.log(`\nfitted: c ${c}, mean tau ${best.m.toFixed(3)} exact ${best.e}/${cs.length}`);
console.log('destinations: ' + Object.entries(dest).filter(([, d]) => d).map(([n, d]) => `${n} -> ${d}`).join('; '));
console.log('still wrong: ' + cs.map((k, i) => [k, best.ts[i]]).filter(([, t]) => t < 1).map(([k, t]) => `${k.who} ${t.toFixed(2)}`).join(', '));
fs.writeFileSync(__dirname + '/dest-fit.json', JSON.stringify({ c, dest }, null, 1));

if (process.env.DB_AVELEY) { // held-out: the Aveley cases (order-test.js CASES), not used in the fit
  const src = fs.readFileSync(__dirname + '/order-test.js', 'utf8');
  const ABBR = eval('(' + src.match(/ABBR = (\{[\s\S]*?\});/)[1] + ')');
  const CASES = eval(src.match(/const CASES = (\[[\s\S]*?\n\])\.map/)[1]).map(k => ({ ...k, who: k.who + ' ' + k.pos, order: typeof k.order === 'string' ? k.order.split(' ').map(a => ABBR[a]) : k.order }));
  const av = load(new DatabaseSync(process.env.DB_AVELEY, { readOnly: true }), CASES);
  const a0 = evalAll(av, {}, 0), a1 = evalAll(av, dest, c);
  console.log(`\nAveley (held out, ${av.length} cases): attributes only ${a0.m.toFixed(3)} exact ${a0.e};  with destinations ${a1.m.toFixed(3)} exact ${a1.e}`);
}
