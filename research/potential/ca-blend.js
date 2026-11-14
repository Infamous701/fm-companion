// Is CA priced on a blend of all the positions a player can play? Raw 0-100 attributes, held-out fifth.
// Usage: node --max-old-space-size=12288 ca-blend.js <raw-attributes.csv>
const fs = require('fs');
const lines = fs.readFileSync(process.argv[2], 'utf8').trim().split(/\r?\n/);
const head = lines[0].split(',');
const parse = l => { const out = []; let cur = '', q = false; for (const ch of l) { if (q) { if (ch === '"') q = false; else cur += ch; } else if (ch === '"') q = true; else if (ch === ',') { out.push(cur); cur = ''; } else cur += ch; } out.push(cur); return out; };
const POS = ['GK', 'DL', 'DC', 'DR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST', 'WBL', 'WBR'];
const GRP = { GK: 'GK', DC: 'DC', DL: 'FB', DR: 'FB', WBL: 'FB', WBR: 'FB', DM: 'DM', MC: 'MC', ML: 'W', MR: 'W', AML: 'W', AMR: 'W', AMC: 'AMC', ST: 'ST' };
const GROUPS = ['GK', 'DC', 'FB', 'DM', 'MC', 'W', 'AMC', 'ST'];
const ai = head.indexOf('crossing'), ATT = head.slice(ai), NA = ATT.length;
const P = [];
for (const l of lines.slice(1)) {
  const v = parse(l), pos = Object.fromEntries(POS.map(p => [p, +v[head.indexOf(p)]]));
  const gr = Object.fromEntries(GROUPS.map(g => [g, Math.max(...POS.filter(p => GRP[p] === g).map(p => pos[p]))]));
  const x = new Float64Array(NA); for (let j = 0; j < NA; j++) x[j] = +v[ai + j] / 5; // 0-20 scale with decimals
  P.push({ uid: +v[0], name: v[1], ca: +v[4], gr, x, n15: POS.filter(p => pos[p] >= 15).length });
}
const train = P.filter(p => p.uid % 5), test = P.filter(p => !(p.uid % 5));

function solveRows(rows, feat, k) {
  const A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const r of rows) { const x = feat(r); for (let i = 0; i < k; i++) { const xi = x[i]; if (!xi) continue; b[i] += xi * r.ca; const Ai = A[i]; for (let j = i; j < k; j++) Ai[j] += xi * x[j]; } }
  for (let i = 0; i < k; i++) { for (let j = 0; j < i; j++) A[i][j] = A[j][i]; A[i][i] += 1e-4; }
  for (let p = 0; p < k; p++) { let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r; [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const f = A[r][p] / A[p][p]; if (!f) continue; for (let q = p; q < k; q++) A[r][q] -= f * A[p][q]; b[r] -= f * b[p]; } }
  const w = new Float64Array(k); for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; } return w;
}
const dot = (w, x) => { let s = 0; for (let i = 0; i < x.length; i++) s += w[i] * x[i]; return s; };
function report(label, pred) {
  const r = test.map(p => p.ca - pred(p)), sd = a => Math.sqrt(a.reduce((s, v) => s + v * v, 0) / a.length);
  const byN = [[1, 2], [2, 3], [3, 5], [5, 15]].map(([lo, hi]) => { const v = test.map((p, i) => [p, r[i]]).filter(([p]) => p.n15 >= lo && p.n15 < hi).map(([, x]) => x); return `${lo}${hi - lo > 1 ? '-' + (hi - 1) : ''}: ${sd(v).toFixed(2)}`; });
  console.log(`${label.padEnd(40)} sd ${sd(r).toFixed(2)}  within 1: ${(r.filter(v => Math.abs(v) <= 1).length / r.length * 100).toFixed(0)}%  within 2: ${(r.filter(v => Math.abs(v) <= 2).length / r.length * 100).toFixed(0)}%  max ${Math.max(...r.map(Math.abs)).toFixed(1)}   by positions 15+ ${byN.join(', ')}`);
}

// Baseline: weights of the best group only.
const best = p => GROUPS.reduce((b, g) => p.gr[g] > p.gr[b] ? g : b, 'GK');
const W1 = {}; for (const g of GROUPS) W1[g] = solveRows(train.filter(p => best(p) === g), p => [1, ...p.x], NA + 1);
report('best position only', p => dot(W1[best(p)], [1, ...p.x]));

// Blend: weights = sum over groups of share_g * W_g, share_g = h(rating_g) / sum h. One joint fit.
const blendFeat = h => p => { const s = GROUPS.map(g => h(p.gr[g])), t = s.reduce((a, b) => a + b, 0) || 1; const f = new Float64Array(GROUPS.length * (NA + 1));
  GROUPS.forEach((g, gi) => { const sh = s[gi] / t; if (!sh) return; f[gi * (NA + 1)] = sh; for (let j = 0; j < NA; j++) f[gi * (NA + 1) + 1 + j] = sh * p.x[j]; }); return f; };
for (const [label, h] of [['blend, share = 1 if rated 15+', r => r >= 15 ? 1 : 0], ['blend, share = (rating-10)+', r => Math.max(0, r - 10)], ['blend, share = ((rating-10)+)^2', r => Math.max(0, r - 10) ** 2], ['blend, share = ((rating-5)+)^3', r => Math.max(0, r - 5) ** 3]]) {
  const t0 = Date.now(), f = blendFeat(h), w = solveRows(train, f, GROUPS.length * (NA + 1));
  report(label, p => dot(w, f(p))); fs.writeFileSync(__dirname + '/ca-blend-last.json', JSON.stringify({ label, w: [...w] }));
}

// Max / min over the groups he plays at 15+: refit by reassignment.
for (const mode of ['max', 'min']) {
  let assign = new Map(train.map(p => [p.uid, best(p)])), W = W1;
  for (let it = 0; it < 6; it++) {
    W = {}; for (const g of GROUPS) { const rows = train.filter(p => assign.get(p.uid) === g); W[g] = rows.length > 200 ? solveRows(rows, p => [1, ...p.x], NA + 1) : W1[g]; }
    for (const p of train) { const cand = GROUPS.filter(g => p.gr[g] >= 15); if (!cand.length) continue; const v = cand.map(g => [g, dot(W[g], [1, ...p.x])]); v.sort((a, b) => mode === 'max' ? b[1] - a[1] : a[1] - b[1]); assign.set(p.uid, v[0][0]); }
  }
  report(`${mode} over groups rated 15+`, p => { const cand = GROUPS.filter(g => p.gr[g] >= 15); const vals = (cand.length ? cand : [best(p)]).map(g => dot(W[g], [1, ...p.x])); return mode === 'max' ? Math.max(...vals) : Math.min(...vals); });
}
