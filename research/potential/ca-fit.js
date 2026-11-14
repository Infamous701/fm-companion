// Step 1: can CA be reproduced from the scanned (1-20) attributes? Least squares per best position,
// on players with exactly one position rated 18+ (one natural position), read-only.
// Usage: node --experimental-sqlite --no-warnings ca-fit.js <db> [minNatural=18]
const { DatabaseSync } = require('node:sqlite');
const db = new DatabaseSync(process.argv[2], { readOnly: true });
const MIN = Number(process.argv[3] || 18);
const attrs = db.prepare('SELECT attribute_id id, name FROM attribute WHERE attribute_id <= 54 ORDER BY attribute_id').all();
const idx = new Map(attrs.map((a, i) => [a.id, i]));
const players = db.prepare('SELECT person_uid uid, current_ability ca, potential_ability pa, best_position bp FROM player').all();
const row = new Map(players.map((p, i) => [p.uid, i]));
const N = attrs.length, X = new Float64Array(players.length * N).fill(NaN);
for (const r of db.prepare('SELECT person_uid, attribute_id, value FROM player_attribute WHERE attribute_id <= 54').all()) {
  const i = row.get(r.person_uid); if (i !== undefined) X[i * N + idx.get(r.attribute_id)] = r.value;
}
const natural = players.map(() => 0);
for (const r of db.prepare('SELECT person_uid, COUNT(*) n FROM player_position WHERE rating >= ? GROUP BY person_uid').all(MIN)) { const i = row.get(r.person_uid); if (i !== undefined) natural[i] = r.n; }

// Least squares with an intercept; drops attributes that are constant/missing in the group.
function ols(rows, cols) {
  const k = cols.length + 1, A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const i of rows) {
    const x = [1, ...cols.map(c => X[i * N + c])], y = players[i].ca;
    for (let p = 0; p < k; p++) { b[p] += x[p] * y; for (let q = 0; q < k; q++) A[p][q] += x[p] * x[q]; }
  }
  for (let p = 0; p < k; p++) A[p][p] += 1e-6;
  // Gaussian elimination
  for (let p = 0; p < k; p++) {
    let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r;
    [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const f = A[r][p] / A[p][p]; for (let q = p; q < k; q++) A[r][q] -= f * A[p][q]; b[r] -= f * b[p]; }
  }
  const w = new Float64Array(k);
  for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; }
  return w;
}
const pred = (i, cols, w) => w[0] + cols.reduce((s, c, j) => s + w[j + 1] * X[i * N + c], 0);
for (const pos of ['GK', 'DC', 'DL', 'DM', 'MC', 'AMC', 'AML', 'ST']) {
  const rows = players.map((p, i) => i).filter(i => players[i].bp === pos && natural[i] === 1);
  const cols = attrs.map((a, j) => j).filter(j => rows.some(i => !Number.isNaN(X[i * N + j])) && rows.every(i => !Number.isNaN(X[i * N + j])));
  // hold out every 5th player
  const train = rows.filter((_, k) => k % 5), test = rows.filter((_, k) => !(k % 5));
  const w = ols(train, cols);
  const res = test.map(i => players[i].ca - pred(i, cols, w));
  const sd = Math.sqrt(res.reduce((s, r) => s + r * r, 0) / res.length);
  const mean = test.reduce((s, i) => s + players[i].ca, 0) / test.length;
  const tot = Math.sqrt(test.reduce((s, i) => s + (players[i].ca - mean) ** 2, 0) / test.length);
  const within5 = res.filter(r => Math.abs(r) <= 5).length / res.length;
  const top = cols.map((c, j) => [attrs[c].name, w[j + 1]]).sort((a, b) => b[1] - a[1]);
  console.log(`\n== ${pos}: ${rows.length} players (test ${test.length}), CA sd ${tot.toFixed(1)} -> residual sd ${sd.toFixed(2)}, R2 ${(1 - sd * sd / tot / tot).toFixed(4)}, within 5 CA: ${(within5 * 100).toFixed(0)}%, intercept ${w[0].toFixed(1)}`);
  console.log('  biggest weights: ' + top.slice(0, 14).map(([n, v]) => `${n} ${v.toFixed(2)}`).join(', '));
  console.log('  near zero (|w|<0.3): ' + top.filter(([, v]) => Math.abs(v) < 0.3).map(([n, v]) => `${n} ${v.toFixed(2)}`).join(', '));
}
