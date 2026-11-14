// Fit attribute weights per position on one save, test on the other (single-natural players).
const { DatabaseSync } = require('node:sqlite');
function load(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  const names = db.prepare('SELECT attribute_id id, name FROM attribute WHERE attribute_id <= 54 ORDER BY attribute_id').all();
  const players = db.prepare('SELECT person_uid uid, current_ability ca, best_position bp FROM player').all();
  const row = new Map(players.map((p, i) => [p.uid, i])); const byName = new Map(names.map(a => [a.id, a.name]));
  for (const p of players) p.a = {};
  for (const r of db.prepare('SELECT person_uid, attribute_id, value FROM player_attribute WHERE attribute_id <= 54').all()) { const i = row.get(r.person_uid); if (i !== undefined) players[i].a[byName.get(r.attribute_id)] = r.value; }
  const nat = new Map(db.prepare('SELECT person_uid, COUNT(*) n FROM player_position WHERE rating >= 18 GROUP BY person_uid').all().map(r => [r.person_uid, r.n]));
  return players.filter(p => nat.get(p.uid) === 1);
}
function ols(ps, cols) {
  const k = cols.length + 1, A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const p of ps) { const x = [1, ...cols.map(c => p.a[c])]; for (let i = 0; i < k; i++) { b[i] += x[i] * p.ca; for (let j = 0; j < k; j++) A[i][j] += x[i] * x[j]; } }
  for (let i = 0; i < k; i++) A[i][i] += 1e-6;
  for (let p = 0; p < k; p++) { let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r; [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const g = A[r][p] / A[p][p]; for (let q = p; q < k; q++) A[r][q] -= g * A[p][q]; b[r] -= g * b[p]; } }
  const w = new Float64Array(k); for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; } return w;
}
const L = load(process.argv[2]), V = load(process.argv[3]);
const sd = (ps, cols, w) => Math.sqrt(ps.reduce((s, p) => s + (p.ca - (w[0] + cols.reduce((t, c, j) => t + w[j + 1] * p.a[c], 0))) ** 2, 0) / ps.length);
for (const pos of ['GK', 'DC', 'MC', 'AML', 'ST']) {
  const l = L.filter(p => p.bp === pos), v = V.filter(p => p.bp === pos);
  const cols = Object.keys(l[0].a).filter(c => l.every(p => p.a[c] !== undefined) && v.every(p => p.a[c] !== undefined));
  const wl = ols(l, cols), wv = ols(v, cols);
  const corr = (() => { const x = [...wl.slice(1)], y = [...wv.slice(1)], mx = x.reduce((a, b) => a + b) / x.length, my = y.reduce((a, b) => a + b) / y.length; let sxy = 0, sxx = 0, syy = 0; x.forEach((_, i) => { sxy += (x[i] - mx) * (y[i] - my); sxx += (x[i] - mx) ** 2; syy += (y[i] - my) ** 2; }); return sxy / Math.sqrt(sxx * syy); })();
  console.log(`${pos.padEnd(4)} Liverpool ${l.length}, Aveley ${v.length}: Aveley CA from Liverpool weights sd ${sd(v, cols, wl).toFixed(2)} (own fit ${sd(v, cols, wv).toFixed(2)}); weights correlate r ${corr.toFixed(3)}`);
}
