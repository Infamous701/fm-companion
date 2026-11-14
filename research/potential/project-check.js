// Step 3: predict 2030 attributes from 2026 attributes + the real 2030 CA. Fit on 4/5 of the matched players, test on the rest.
const { pairs, ATTRS, GROUP } = require('./growth-load.js');
const fs = require('fs');
const P = pairs(process.env.DB_START || 'fm-liverpool.db', process.env.DB_LATER || 'fm-companion-aveley.db').pairs.filter(p => p.bp === p.bp2 && Object.keys(p.a0).length > 30);
for (const p of P) { p.g = GROUP[p.bp]; p.d = p.ca1 - p.ca0; }
const GKONLY = ['aerial_reach', 'command_of_area', 'communication', 'eccentricity', 'handling', 'kicking', 'one_on_ones', 'punching', 'reflexes', 'rushing_out', 'throwing'];
const VISIBLE = ATTRS.slice(0, 49); // 36 outfield + feet + GK attributes; hidden ones excluded from scoring
const shown = g => VISIBLE.filter(a => g === 'GK' ? !['crossing', 'dribbling', 'finishing', 'heading', 'long_shots', 'marking', 'tackling', 'off_the_ball', 'corners', 'long_throws'].includes(a) : !GKONLY.includes(a));
const train = P.filter(p => p.uid % 5), test = P.filter(p => !(p.uid % 5));
const G = ['GK', 'DC', 'FB', 'DM', 'MC', 'W', 'AMC', 'ST'];
const mean = (p, g) => { const s = shown(g).filter(a => !['left_foot', 'right_foot'].includes(a)); return s.reduce((t, a) => t + p.a0[a], 0) / s.length; };

function solve(rows, feat, y) {
  const k = feat(rows[0]).length, A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const r of rows) { const x = feat(r), v = y(r); for (let i = 0; i < k; i++) { b[i] += x[i] * v; for (let j = 0; j < k; j++) A[i][j] += x[i] * x[j]; } }
  for (let i = 0; i < k; i++) A[i][i] += 1e-3;
  for (let p = 0; p < k; p++) { let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r; [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const f = A[r][p] / A[p][p]; for (let q = p; q < k; q++) A[r][q] -= f * A[p][q]; b[r] -= f * b[p]; } }
  const w = new Float64Array(k); for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; } return w;
}
const dot = (w, x) => x.reduce((s, v, i) => s + v * w[i], 0);
const clamp = v => Math.max(1, Math.min(20, v));

// CA weights (step 1) per group, fitted on the 2026 attributes of the training players.
const caW = {};
for (const g of G) { const s = shown(g); caW[g] = { s, w: solve(train.filter(p => p.g === g), p => [1, ...s.map(a => p.a0[a])], p => p.ca0) }; }
const caOf = (g, a) => dot(caW[g].w, [1, ...caW[g].s.map(x => a[x])]);

// C: average change per CA point, per group, age band and direction.
const band = p => p.age < 18 ? 0 : p.age < 21 ? 1 : p.age < 24 ? 2 : p.age < 28 ? 3 : 4;
const avg = {};
for (const p of train) { const k = `${p.g}|${band(p)}|${p.d >= 0 ? '+' : '-'}`; const t = (avg[k] ||= { d: 0, a: {} }); t.d += p.d; for (const a of shown(p.g)) t.a[a] = (t.a[a] || 0) + (p.a1[a] - p.a0[a]); }

// D: regression per group and attribute.
const feat = a => p => { const dp = Math.max(p.d, 0), dn = Math.min(p.d, 0), m = p.m ??= mean(p, p.g), x0 = p.a0[a], age = p.age - 20;
  return [1, x0, m, age, dp, dn, dp * x0, dn * x0, dp * m, dn * m, dp * age, dn * age, x0 * age]; };
const reg = {};
for (const g of G) { reg[g] = {}; const rows = train.filter(p => p.g === g); for (const a of shown(g)) reg[g][a] = solve(rows, feat(a), p => p.a1[a]); }

// Projectors: (p, targetCA) -> attributes
function rescale(p, pred, target) { // shift the predicted change so the CA formula lands on target (only attributes that cost CA move)
  const s = caW[p.g].s, w = caW[p.g].w; let out = { ...pred };
  for (let it = 0; it < 6; it++) {
    const gap = target - caOf(p.g, { ...p.a0, ...out }) - (p.ca0 - caOf(p.g, p.a0)); // keep the player's own CA offset
    if (Math.abs(gap) < 0.05) break;
    const move = s.map((a, j) => [a, w[j + 1]]).filter(([a, wj]) => wj > 0.05 && !['left_foot', 'right_foot'].includes(a) && (gap > 0 ? out[a] < 20 : out[a] > 1));
    const ww = move.reduce((t, [, wj]) => t + wj * wj, 0); if (!ww) break;
    for (const [a, wj] of move) out[a] = clamp(out[a] + gap * wj / ww);
  }
  return out;
}
const M = {
  'A no change': p => ({ ...p.a0 }),
  'B uniform': p => { const s = caW[p.g].s.filter(a => !['left_foot', 'right_foot'].includes(a)), w = caW[p.g].w; const per = p.d / caW[p.g].s.reduce((t, a, j) => t + (s.includes(a) ? w[j + 1] : 0), 0);
    return Object.fromEntries(shown(p.g).map(a => [a, s.includes(a) ? clamp(p.a0[a] + per) : p.a0[a]])); },
  'C average growth': p => { const t = avg[`${p.g}|${band(p)}|${p.d >= 0 ? '+' : '-'}`]; return Object.fromEntries(shown(p.g).map(a => [a, clamp(p.a0[a] + (t && t.d ? t.a[a] / t.d * p.d : 0))])); },
  'D regression': p => Object.fromEntries(shown(p.g).map(a => [a, clamp(dot(reg[p.g][a], feat(a)(p)))])),
};
M['E regression + CA fit'] = p => rescale(p, M['D regression'](p), p.ca1);

function score(name, f, rows) {
  let err = 0, n = 0, err1 = 0, ok1 = 0, caErr = 0;
  for (const p of rows) { const pr = f(p); for (const a of shown(p.g)) { const e = Math.abs(Math.round(pr[a]) - p.a1[a]); err += e; n++; if (e <= 1) ok1++; }
    caErr += Math.abs((caOf(p.g, pr) - caOf(p.g, p.a0)) - (caOf(p.g, p.a1) - caOf(p.g, p.a0))); }
  return `${name.padEnd(24)} mean error ${(err / n).toFixed(2)}, within 1: ${(ok1 / n * 100).toFixed(0)}%, CA-formula gap ${(caErr / rows.length).toFixed(1)}`;
}
// Target = the PA the tool would see in 2026 (Liverpool save), only where it is the same PA in both saves.
const atPA = f => p => f({ ...p, d: p.pa0 - p.ca0, ca1: p.pa0, m: undefined });
M['E at 2026 PA'] = atPA(p => rescale(p, M['D regression'](p), p.ca1));
const reached = test.filter(p => p.ca1 >= p.pa1 - 2 && p.pa0 === p.pa1 && p.pa0 - p.ca0 >= 5);
const sets = {
  'goalkeepers, all held out': test.filter(p => p.g === 'GK'),
  'goalkeepers, under 21, gained 15+ CA': test.filter(p => p.g === 'GK' && p.age < 21 && p.d >= 15),
  'outfield, under 21, gained 15+ CA': test.filter(p => p.g !== 'GK' && p.age < 21 && p.d >= 15),
  'reached PA by 2030 (CA within 2 of PA, same PA in both saves, 5+ CA to grow)': reached,
  'of those, 15+ CA to grow': reached.filter(p => p.pa0 - p.ca0 >= 15),
};
for (const [label, rows] of Object.entries(sets)) {
  console.log(`\n== ${label} (${rows.length})`);
  for (const [n, f] of Object.entries(M)) console.log('  ' + score(n, f, rows));
}
const r15 = sets['of those, 15+ CA to grow'];
if (r15.length) {
  const grow = r15.map(p => p.pa0 - p.ca0).sort((x, y) => x - y);
  const groups = r15.reduce((t, p) => (t[p.g] = (t[p.g] || 0) + 1, t), {});
  console.log(`\n   ages ${Math.min(...r15.map(p => p.age)).toFixed(0)}-${Math.max(...r15.map(p => p.age)).toFixed(0)}, CA to grow median ${grow[grow.length >> 1]}, groups ${JSON.stringify(groups)}`);
}
