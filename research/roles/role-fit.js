// Experiment: score every player for every IP role in roles/fm27.json, read-only against fm-companion.db.
// Usage: node --experimental-sqlite --no-warnings role-fit.js <repo dir> [uid ...]
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const path = require('path');
const repo = process.argv[2];
const showUids = process.argv.slice(3).map(Number);

const rolesFile = JSON.parse(fs.readFileSync(path.join(repo, 'roles', 'fm27.json'), 'utf8'));
const W = rolesFile.weights;
const roles = rolesFile.roles.filter(r => r.phase === 'ip');
const db = new DatabaseSync(process.env.DB || path.join(repo, 'fm-companion.db'), { readOnly: true });

// Attributes into one byte array per player.
const attrs = db.prepare('SELECT attribute_id, name FROM attribute').all();
const attrIndex = new Map(attrs.map((a, i) => [a.name, i]));
const idToIndex = new Map(attrs.map((a, i) => [a.attribute_id, i]));
const N = attrs.length;
const players = db.prepare(`SELECT p.person_uid uid, p.current_ability ca, p.potential_ability pa, p.best_position best,
  p.meta_score meta, pe.display_name name, cl.name club, CAST((julianday('now') - julianday(pe.birth_date)) / 365.25 AS INT) age
  FROM player p JOIN person pe ON pe.person_uid = p.person_uid
  LEFT JOIN contract co ON co.person_uid = p.person_uid LEFT JOIN club cl ON cl.club_uid = co.club_uid`).all();
const row = new Map(players.map((p, i) => [p.uid, i]));
const A = new Uint8Array(players.length * N);
const byAttr = db.prepare('SELECT person_uid, value FROM player_attribute WHERE attribute_id = ?');
for (const a of attrs) {
  const k = idToIndex.get(a.attribute_id);
  for (const r of byAttr.all(a.attribute_id)) { const i = row.get(r.person_uid); if (i !== undefined) A[i * N + k] = r.value; }
}
const pos = players.map(() => ({}));
for (const r of db.prepare('SELECT person_uid, position, rating FROM player_position').all()) {
  const i = row.get(r.person_uid); if (i !== undefined) pos[i][r.position] = r.rating;
}

// Compiled roles: attribute indices and weights.
for (const r of roles) {
  r.idx = [...r.key.map(a => [attrIndex.get(a), W.key]), ...r.preferable.map(a => [attrIndex.get(a), W.preferable])];
  for (const [i] of r.idx) if (i === undefined) throw new Error(`unknown attribute in ${r.name}`);
  r.wsum = r.idx.reduce((s, [, w]) => s + w, 0);
}
const fit = (i, r) => { let s = 0; for (const [a, w] of r.idx) s += A[i * N + a] * w; return s / r.wsum; };
const f1 = x => x.toFixed(1);

// 1. Named players: every role at every position they rate 15+ at.
for (const uid of showUids) {
  const i = row.get(uid); if (i === undefined) { console.log(`uid ${uid}: not found`); continue; }
  const p = players[i];
  console.log(`\n== ${p.name} (${p.club}, CA ${p.ca}, best ${p.best})`);
  for (const [ps, rating] of Object.entries(pos[i]).sort((a, b) => b[1] - a[1])) {
    if (rating < 15) continue;
    const list = roles.filter(r => r.positions.includes(ps)).map(r => [r.name, fit(i, r)]).sort((a, b) => b[1] - a[1]);
    console.log(`  ${ps} (${rating}): ` + list.map(([n, s]) => `${n} ${f1(s)}`).join(', '));
  }
}

// 2. Does fit track quality? Correlation of best-position best-role fit with CA, among players with a natural position.
const best = players.map((p, i) => {
  const rs = roles.filter(r => r.positions.includes(p.best)); if (!rs.length) return null;
  let top = null; for (const r of rs) { const s = fit(i, r); if (!top || s > top.s) top = { r: r.name, s }; } return top;
});
const corr = (xs, ys) => { const n = xs.length, mx = xs.reduce((a, b) => a + b) / n, my = ys.reduce((a, b) => a + b) / n;
  let sxy = 0, sxx = 0, syy = 0; for (let k = 0; k < n; k++) { sxy += (xs[k] - mx) * (ys[k] - my); sxx += (xs[k] - mx) ** 2; syy += (ys[k] - my) ** 2; }
  return sxy / Math.sqrt(sxx * syy); };
const idxs = players.map((_, i) => i).filter(i => best[i] && players[i].best !== 'GK');
const idxsGk = players.map((_, i) => i).filter(i => best[i] && players[i].best === 'GK');
console.log(`\n== Best role fit at best position vs CA: outfield r = ${corr(idxs.map(i => best[i].s), idxs.map(i => players[i].ca)).toFixed(3)} (${idxs.length} players), GK r = ${corr(idxsGk.map(i => best[i].s), idxsGk.map(i => players[i].ca)).toFixed(3)} (${idxsGk.length})`);
const withMeta = idxs.filter(i => players[i].meta != null);
if (withMeta.length) console.log(`   vs meta_score: r = ${corr(withMeta.map(i => best[i].s), withMeta.map(i => players[i].meta)).toFixed(3)}`);

// 3. Fit by CA band (best role at best position): where would star bands sit?
console.log('\n== Best role fit at best position, by CA band (outfield): median [p10-p90]');
const q = (a, p) => a[Math.min(a.length - 1, Math.floor(p * a.length))];
for (const [lo, hi] of [[0, 60], [60, 80], [80, 100], [100, 120], [120, 140], [140, 160], [160, 180], [180, 201]]) {
  const v = idxs.filter(i => players[i].ca >= lo && players[i].ca < hi).map(i => best[i].s).sort((a, b) => a - b);
  if (v.length) console.log(`  CA ${String(lo).padStart(3)}-${hi - 1}: ${f1(q(v, .5))} [${f1(q(v, .1))}-${f1(q(v, .9))}]  (${v.length})`);
}

// 4. Top 8 for some roles among players who rate 18+ at one of the role's positions.
for (const name of ['Poacher', 'Target Forward', 'False Nine', 'Inside Forward', 'Advanced Playmaker', 'Deep-Lying Playmaker', 'Half-Back', 'Ball-Playing Centre-Back', 'No-Nonsense Centre-Back', 'Inside Wing-Back', 'Ball-Playing Goalkeeper']) {
  const r = roles.find(x => x.name === name);
  const top = players.map((p, i) => i).filter(i => r.positions.some(ps => (pos[i][ps] || 0) >= 18))
    .map(i => [i, fit(i, r)]).sort((a, b) => b[1] - a[1]).slice(0, 8);
  console.log(`\n== ${name} (${r.positions.join('/')}): ` + top.map(([i, s]) => `${players[i].name} ${f1(s)} (CA ${players[i].ca})`).join(', '));
}

// 5. Role choice: for natural strikers with CA 150+, which ST role comes out best, and how often.
const tally = {};
for (const i of idxs) if (players[i].best === 'ST' && players[i].ca >= 150) tally[best[i].r] = (tally[best[i].r] || 0) + 1;
console.log('\n== Best ST role among strikers with CA 150+: ' + Object.entries(tally).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${v}`).join(', '));
