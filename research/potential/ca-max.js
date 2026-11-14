// Max over the position groups rated 15+, plus a cost for the other positions (ca-blend.js's loader). Usage: node --max-old-space-size=12288 ca-max.js <raw-attributes.csv>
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

const best = p => GROUPS.reduce((b, g) => p.gr[g] > p.gr[b] ? g : b, 'GK');
const extras = {
  'none': () => [],
  'others (rating-10)+ sorted, top 4 + rest': (p, g) => { const o = GROUPS.filter(x => x !== g).map(x => Math.max(0, p.gr[x] - 10)).sort((a, b) => b - a); return [o[0], o[1], o[2], o[3], o.slice(4).reduce((s, v) => s + v, 0)]; },
  'count of other groups at 12+/15+/18+': (p, g) => { const o = GROUPS.filter(x => x !== g).map(x => p.gr[x]); return [o.filter(r => r >= 12).length, o.filter(r => r >= 15).length, o.filter(r => r >= 18).length]; },
  'per other group: (rating-10)+': (p, g) => GROUPS.map(x => x === g ? 0 : Math.max(0, p.gr[x] - 10)),
};
for (const [label, ex] of Object.entries(extras)) {
  const feat = (p, g) => [1, ...p.x, ...ex(p, g)];
  const k = feat(train[0], 'GK').length;
  let assign = new Map(train.map(p => [p.uid, best(p)])), W = {};
  for (let it = 0; it < 6; it++) {
    for (const g of GROUPS) { const rows = train.filter(p => assign.get(p.uid) === g); W[g] = solveRows(rows, p => feat(p, g), k); }
    for (const p of train) { const cand = GROUPS.filter(g => p.gr[g] >= 15); if (!cand.length) continue; let bg = cand[0], bv = -1e9; for (const g of cand) { const v = dot(W[g], feat(p, g)); if (v > bv) { bv = v; bg = g; } } assign.set(p.uid, bg); }
  }
  report(`max + ${label}`, p => { const cand = GROUPS.filter(g => p.gr[g] >= 15); return Math.max(...(cand.length ? cand : [best(p)]).map(g => dot(W[g], feat(p, g)))); });
}
