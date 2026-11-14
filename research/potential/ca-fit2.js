// CA = intercept + attribute weights (per best position) + a term for the other positions the player can play.
const { DatabaseSync } = require('node:sqlite');
const db = new DatabaseSync(process.argv[2], { readOnly: true });
const attrs = db.prepare('SELECT attribute_id id, name FROM attribute WHERE attribute_id <= 54 ORDER BY attribute_id').all();
const idx = new Map(attrs.map((a, i) => [a.id, i]));
const players = db.prepare('SELECT person_uid uid, current_ability ca, best_position bp FROM player').all();
const row = new Map(players.map((p, i) => [p.uid, i]));
const N = attrs.length, X = new Float64Array(players.length * N).fill(NaN);
for (const r of db.prepare('SELECT person_uid, attribute_id, value FROM player_attribute WHERE attribute_id <= 54').all()) { const i = row.get(r.person_uid); if (i !== undefined) X[i * N + idx.get(r.attribute_id)] = r.value; }
const POS = ['GK', 'DL', 'DC', 'DR', 'WBL', 'WBR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST'];
const R = players.map(() => Object.fromEntries(POS.map(p => [p, 1])));
for (const r of db.prepare('SELECT person_uid, position, rating FROM player_position').all()) { const i = row.get(r.person_uid); if (i !== undefined) R[i][r.position] = r.rating; }
function ols(rows, feat) {
  const k = feat(rows[0]).length, A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const i of rows) { const x = feat(i), y = players[i].ca; for (let p = 0; p < k; p++) { b[p] += x[p] * y; for (let q = 0; q < k; q++) A[p][q] += x[p] * x[q]; } }
  for (let p = 0; p < k; p++) A[p][p] += 1e-6;
  for (let p = 0; p < k; p++) { let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r; [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const g = A[r][p] / A[p][p]; for (let q = p; q < k; q++) A[r][q] -= g * A[p][q]; b[r] -= g * b[p]; } }
  const w = new Float64Array(k); for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; } return w;
}
const groups = { GK: ['GK'], DC: ['DC'], 'DL/DR': ['DL', 'DR'], 'WBL/WBR': ['WBL', 'WBR'], DM: ['DM'], MC: ['MC'], 'ML/MR': ['ML', 'MR'], AMC: ['AMC'], 'AML/AMR': ['AML', 'AMR'], ST: ['ST'] };
let all = [], allBase = [];
console.log('group        players  attrs only   + other positions');
for (const [g, ps] of Object.entries(groups)) {
  const rows = players.map((p, i) => i).filter(i => ps.includes(players[i].bp));
  const cols = attrs.map((a, j) => j).filter(j => rows.every(i => !Number.isNaN(X[i * N + j])));
  const others = i => POS.filter(p => p !== players[i].bp).map(p => R[i][p]);
  // other-position terms: for each other position, max(0, rating - 10) (competence beyond a base level), sorted high to low, top 4
  const extra = i => { const o = others(i).map(r => Math.max(0, r - 10)).sort((a, b) => b - a); return [o[0], o[1], o[2], o[3], o.slice(4).reduce((s, v) => s + v, 0)]; };
  const f0 = i => [1, ...cols.map(c => X[i * N + c])], f1 = i => [...f0(i), ...extra(i)];
  const train = rows.filter((_, k) => k % 5), test = rows.filter((_, k) => !(k % 5));
  const sd = (f, w) => { const res = test.map(i => players[i].ca - f(i).reduce((s, x, j) => s + x * w[j], 0)); return [Math.sqrt(res.reduce((s, r) => s + r * r, 0) / res.length), res]; };
  const w0 = ols(train, f0), w1 = ols(train, f1);
  const [s0, r0] = sd(f0, w0), [s1, r1] = sd(f1, w1);
  all.push(...r1); allBase.push(...r0);
  console.log(`${g.padEnd(10)} ${String(rows.length).padStart(8)}   sd ${s0.toFixed(2)}     sd ${s1.toFixed(2)}   other-position weights (best..4th, rest): ${[...w1.slice(-5)].map(v => v.toFixed(2)).join(' ')}`);
}
const s = a => Math.sqrt(a.reduce((x, r) => x + r * r, 0) / a.length);
console.log(`all held-out players: sd ${s(allBase).toFixed(2)} -> ${s(all).toFixed(2)}; within 3 CA ${(all.filter(r => Math.abs(r) <= 3).length / all.length * 100).toFixed(0)}%, within 5 ${(all.filter(r => Math.abs(r) <= 5).length / all.length * 100).toFixed(0)}%, within 10 ${(all.filter(r => Math.abs(r) <= 10).length / all.length * 100).toFixed(0)}%`);
