// Model: score = key/pref weighted average + bias[role] + c * (familiarity - 20), familiarity = max(own rating, rating where the role moves).
// Cross-validated by player: fit on half the players, test on the other half (both ways). Aveley cases as a further held-out set.
const { DatabaseSync } = require('node:sqlite'); const fs = require('fs');
const [repo, dbFile, ...files] = process.argv.slice(2);
const roles = JSON.parse(fs.readFileSync(repo + '/roles/fm27.json', 'utf8')).roles.filter(r => r.phase === 'ip');
const FIX = { 'box-to-box playmaker': 'Box-to-Box Playmaker', 'box-to-box midfielder': 'Box-to-Box Midfielder', 'half back': 'Half-Back', 'deep lying forward': 'Deep-Lying Forward' };
const OUT = ['corners','crossing','dribbling','finishing','first_touch','free_kicks','heading','long_shots','long_throws','marking','passing','penalty_taking','tackling','technique','aggression','anticipation','bravery','composure','concentration','decisions','determination','flair','leadership','off_the_ball','positioning','teamwork','vision','work_rate','acceleration','agility','balance','jumping_reach','natural_fitness','pace','stamina','strength'];
function load(db, cases) {
  return cases.map(c => {
    const a = Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(c.uid).map(r => [r.attribute, r.value]));
    const rt = Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid=?').all(c.uid).map(r => [r.position, r.rating]));
    const rs = c.order.map(n => { const r = roles.find(y => y.name === n); if (!r) throw new Error(n); return r; });
    return { ...c, a, rt, rs };
  });
}
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const score = (k, r, m) => {
  const un = r.unnecessary || []; const oth = OUT.filter(x => !r.key.includes(x) && !r.preferable.includes(x) && !(r.unnecessary || []).includes(x)); const wo = m.wo || 0;
  const att = (r.key.reduce((t, x) => t + m.wk * k.a[x], 0) + r.preferable.reduce((t, x) => t + k.a[x], 0) + oth.reduce((t, x) => t + wo * k.a[x], 0) - (m.us || 0) * un.reduce((t, x) => t + k.a[x], 0)) / (m.wk * r.key.length + r.preferable.length + wo * oth.length + (m.ud || 0) * un.length);
  const own = k.rt[k.pos] ?? 1, d = m.dest[r.name]; const fam = d ? Math.max(own, k.rt[d] ?? 1) : own;
  return att + (m.bias[r.name] || 0) + m.c * (fam - 20);
};
const evalM = (cs, m) => { const ts = cs.map(k => tau(k.order, Object.fromEntries(k.rs.map(r => [r.name, score(k, r, m)])))); return { m: ts.reduce((x, y) => x + y, 0) / ts.length, e: ts.filter(t => t === 1).length, n: ts.length, ts }; };
const fmt = r => `tau ${r.m.toFixed(3)} exact ${r.e}/${r.n}`;
const BIAS = [-1, -0.6, -0.4, -0.2, 0, 0.2, 0.4, 0.6, 1];
function fitBias(cs, m) { // coordinate descent on per-role bias, roles grouped by position family share no constraint
  m = { ...m, bias: { ...m.bias } }; let best = evalM(cs, m).m;
  const names = [...new Set(cs.flatMap(k => k.order))];
  for (let round = 0; round < 3; round++) for (const n of names) for (const b of BIAS) { const t = { ...m, bias: { ...m.bias, [n]: b } }; const v = evalM(cs, t).m; if (v > best + 1e-9) { best = v; m = t; } }
  return m;
}
const cases = [];
for (const f of files) for (const p of JSON.parse(fs.readFileSync(f, 'utf8')).players) if (!p.skipped) for (const q of p.positions) if (!q.no_roles)
  cases.push({ who: `${p.name} ${q.pos}`, uid: p.uid, pos: q.pos, order: q.roles.map(x => FIX[x.name.toLowerCase()] || x.name) });
const cs = load(new DatabaseSync(dbFile, { readOnly: true }), cases);
let av = [];
if (process.env.DB_AVELEY) {
  const src = fs.readFileSync(__dirname + '/order-test.js', 'utf8');
  const ABBR = eval('(' + src.match(/ABBR = (\{[\s\S]*?\});/)[1] + ')');
  const CASES = eval(src.match(/const CASES = (\[[\s\S]*?\n\])\.map/)[1]).map(k => ({ ...k, who: k.who + ' ' + k.pos, order: typeof k.order === 'string' ? k.order.split(' ').map(a => ABBR[a]) : k.order }));
  av = load(new DatabaseSync(process.env.DB_AVELEY, { readOnly: true }), CASES);
}
const D4 = { 'Inside Forward': 'AMC', 'Inside Winger': 'AMC', 'Playmaking Winger': 'AMC', 'Advanced Centre-Back': 'DM' };
const MODELS = {
  'attributes only (key3)': { wk: 3, c: 0, dest: {}, bias: {} },
  'key3 + 4 moves, c .12': { wk: 3, c: 0.12, dest: D4, bias: {} },
  'key3 + 4 moves + F9->AMC, SS->ST, WF->ST': { wk: 3, c: 0.12, dest: { ...D4, 'False Nine': 'AMC', 'Second Striker': 'ST', 'Wide Forward': 'ST' }, bias: {} },
  'key3 + F9->AMC only extra': { wk: 3, c: 0.12, dest: { ...D4, 'False Nine': 'AMC' }, bias: {} },
  'key3 + WF->ST only extra': { wk: 3, c: 0.12, dest: { ...D4, 'Wide Forward': 'ST' }, bias: {} },
};
console.log(`${cs.length} Liverpool cases from ${new Set(cs.map(k => k.uid)).size} players; ${av.length} Aveley cases`);
for (const [n, m] of Object.entries(MODELS)) console.log(`${n.padEnd(44)} Liverpool ${fmt(evalM(cs, m))}   Aveley ${av.length ? fmt(evalM(av, m)) : '-'}`);
for (const c of [0.06, 0.12, 0.2, 0.3]) console.log(`  c ${c}: Liverpool ${fmt(evalM(cs, { ...MODELS['key3 + 4 moves, c .12'], c }))}`);
for (const wk of [2, 3, 4]) console.log(`  key x${wk}: Liverpool ${fmt(evalM(cs, { ...MODELS['key3 + 4 moves, c .12'], wk }))}`);

const b5 = MODELS['key3 + 4 moves, c .12'];
const dc = cs.filter(k => k.pos === 'DC'), avdc = av.filter(k => k.pos === 'DC');
const show = (l, m) => console.log(`${l.padEnd(40)} Liverpool ${fmt(evalM(cs, m))}  DC ${fmt(evalM(dc, m))}  Aveley ${fmt(evalM(av, m))}`);
show('baseline (4 moves)', b5);
for (const ud of []) show(`unnecessary in denominator x${ud}`, { ...b5, ud });
for (const us of [1, 1.5, 2, 2.5]) show(`unnecessary subtracted x${us}`, { ...b5, us });
for (const us of []) show(`unnecessary as negative key: -${us}, denom +${us}`, { ...b5, us, ud: us });
