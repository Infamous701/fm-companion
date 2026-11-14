// CA from attributes: raw 0-100 values vs the same values rounded to the displayed 1-20 scale. Held-out fifth.
const fs = require('fs');
const lines = fs.readFileSync(process.argv[2], 'utf8').trim().split(/\r?\n/);
const head = lines[0].split(',');
const parse = l => { const out = []; let cur = '', q = false; for (const ch of l) { if (q) { if (ch === '"') q = false; else cur += ch; } else if (ch === '"') q = true; else if (ch === ',') { out.push(cur); cur = ''; } else cur += ch; } out.push(cur); return out; };
const POS = ['GK', 'DL', 'DC', 'DR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST', 'WBL', 'WBR'];
const ATT = head.slice(head.indexOf('crossing'));
const P = lines.slice(1).map(l => { const v = parse(l), o = {}; head.forEach((h, i) => o[h] = v[i]); return {
  uid: +o.uid, ca: +o.ca, pa: +o.pa, pos: Object.fromEntries(POS.map(p => [p, +o[p]])), raw: Object.fromEntries(ATT.map(a => [a, +o[a]])) }; });
for (const p of P) { p.best = POS.reduce((b, x) => p.pos[x] > p.pos[b] ? x : b, 'GK'); p.disp = Object.fromEntries(ATT.map(a => [a, Math.min(20, Math.floor((p.raw[a] * 2 + 5) / 10))])); }
const G = { GK: 'GK', DC: 'DC', DL: 'FB', DR: 'FB', WBL: 'FB', WBR: 'FB', DM: 'DM', MC: 'MC', ML: 'W', MR: 'W', AML: 'W', AMR: 'W', AMC: 'AMC', ST: 'ST' };
function solve(rows, feat) {
  const k = feat(rows[0]).length, A = Array.from({ length: k }, () => new Float64Array(k)), b = new Float64Array(k);
  for (const r of rows) { const x = feat(r); for (let i = 0; i < k; i++) { b[i] += x[i] * r.ca; for (let j = 0; j < k; j++) A[i][j] += x[i] * x[j]; } }
  for (let i = 0; i < k; i++) A[i][i] += 1e-6;
  for (let p = 0; p < k; p++) { let m = p; for (let r = p + 1; r < k; r++) if (Math.abs(A[r][p]) > Math.abs(A[m][p])) m = r; [A[p], A[m]] = [A[m], A[p]]; [b[p], b[m]] = [b[m], b[p]];
    for (let r = p + 1; r < k; r++) { const f = A[r][p] / A[p][p]; for (let q = p; q < k; q++) A[r][q] -= f * A[p][q]; b[r] -= f * b[p]; } }
  const w = new Float64Array(k); for (let p = k - 1; p >= 0; p--) { let s = b[p]; for (let q = p + 1; q < k; q++) s -= A[p][q] * w[q]; w[p] = s / A[p][p]; } return w;
}
const dot = (w, x) => x.reduce((s, v, i) => s + v * w[i], 0);
const others = p => { const o = POS.filter(x => x !== p.best).map(x => Math.max(0, p.pos[x] - 10)).sort((a, b) => b - a); return [o[0], o[1], o[2], o[3], o.slice(4).reduce((s, v) => s + v, 0)]; };
const MODELS = {
  'displayed 1-20': p => [1, ...ATT.map(a => p.disp[a])],
  'raw 0-100': p => [1, ...ATT.map(a => p.raw[a])],
  'displayed + positions': p => [1, ...ATT.map(a => p.disp[a]), ...others(p)],
  'raw + positions': p => [1, ...ATT.map(a => p.raw[a]), ...others(p)],
};
const single = p => POS.filter(x => p.pos[x] >= 18).length === 1;
for (const [label, sel] of [['one natural position', single], ['all players', () => true]]) {
  console.log(`\n== ${label}`);
  const res = {};
  for (const g of [...new Set(Object.values(G))]) {
    const rows = P.filter(p => G[p.best] === g && sel(p)), train = rows.filter(p => p.uid % 5), test = rows.filter(p => !(p.uid % 5));
    for (const [m, f] of Object.entries(MODELS)) { const w = solve(train, f); for (const p of test) (res[m] ||= []).push(p.ca - dot(w, f(p))); (res[m + '|' + g] ||= []).push(...test.map(p => p.ca - dot(w, f(p)))); }
  }
  const sd = a => Math.sqrt(a.reduce((s, r) => s + r * r, 0) / a.length), pct = (a, t) => (a.filter(r => Math.abs(r) <= t).length / a.length * 100).toFixed(1);
  for (const m of Object.keys(MODELS)) console.log(`  ${m.padEnd(24)} sd ${sd(res[m]).toFixed(2)}  within 1: ${pct(res[m], 1)}%  within 2: ${pct(res[m], 2)}%  within 5: ${pct(res[m], 5)}%  max ${Math.max(...res[m].map(Math.abs)).toFixed(1)}   (n ${res[m].length})`);
  console.log('  by group (raw + positions): ' + [...new Set(Object.values(G))].map(g => `${g} ${sd(res['raw + positions|' + g]).toFixed(2)}`).join(', '));
}
