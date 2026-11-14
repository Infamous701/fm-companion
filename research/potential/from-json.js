// Independent implementation that uses only models/fm27-potential.json; scored on the same held-out players as project.js.
const fs = require('fs'); const { pairs } = require('./growth-load.js');
const J = JSON.parse(fs.readFileSync(require('path').join(__dirname, '../../models/fm27-potential.json'), 'utf8'));
const dot = (w, x) => x.reduce((s, v, i) => s + v * w[i], 0), clamp = v => Math.max(1, Math.min(20, v));
const L = J.projection.limits;
// The regression only inside its range (projection.limits); beyond it, the CA fit spreads the rest by CA cost.
function fit(a0all, out, group, ca, goal) {
  const s = J.ca.attributes[group], w = J.ca.weights[group], caOf = v => dot(w, [1, ...s.map(x => v[x])]), off = ca - caOf(a0all);
  for (let it = 0; it < 30; it++) { const gap = goal - caOf({ ...a0all, ...out }) - off; if (Math.abs(gap) < 0.05) break;
    const mv = s.map((a, j) => [a, w[j + 1]]).filter(([a, wj]) => wj > 0.05 && !J.fixed.includes(a) && (gap > 0 ? out[a] < 20 : out[a] > 1)); const ww = mv.reduce((t, [, wj]) => t + wj * wj, 0); if (!ww) break;
    for (const [a, wj] of mv) out[a] = clamp(out[a] + gap * wj / ww); }
  return out;
}
function project(a0all, group, ca, target, years) {
  const W = J.projection.weights[group], attrs = Object.keys(W);
  const nf = attrs.filter(a => !['left_foot', 'right_foot'].includes(a));
  const m = nf.reduce((t, a) => t + a0all[a], 0) / nf.length;
  const mid = ca + Math.max(-L.max_change, Math.min(L.max_change, target - ca));
  // Growth was learned from players up to about age_max; decline from all ages, so only growth holds the age.
  const d = mid - ca, dp = Math.max(d, 0), dn = Math.min(d, 0), age = (d > 0 ? Math.max(L.age_min, Math.min(L.age_max, years)) : years) - 20, out = {};
  for (const a of attrs) { const x = a0all[a]; out[a] = J.fixed.includes(a) ? x : clamp(dot(W[a], [1, x, m, age, dp, dn, dp * x, dn * x, dp * m, dn * m, dp * age, dn * age, x * age])); }
  fit(a0all, out, group, ca, mid);
  if (target !== mid) fit(a0all, out, group, ca, target);
  return out;
}
const P = pairs(process.env.DB_START || 'fm-liverpool.db', process.env.DB_LATER || 'fm-companion-aveley.db').pairs.filter(p => p.bp === p.bp2 && Object.keys(p.a0).length > 30 && !(p.uid % 5));
for (const p of P) { p.g = J.groups[p.bp]; p.d = p.ca1 - p.ca0; }
const sets = { 'outfield, under 21, gained 15+ CA': P.filter(p => p.g !== 'GK' && p.age < 21 && p.d >= 15), 'goalkeepers, under 21, gained 15+ CA': P.filter(p => p.g === 'GK' && p.age < 21 && p.d >= 15), 'all held out': P,
  'over 28, lost 10+ CA': P.filter(p => p.age >= 28 && p.d <= -10),
  'reached PA, 15+ to grow (target = 2026 PA)': P.filter(p => p.ca1 >= p.pa1 - 2 && p.pa0 === p.pa1 && p.pa0 - p.ca0 >= 15) };
for (const [label, rows] of Object.entries(sets)) {
  let e = 0, n = 0, ok = 0; const per = {};
  for (const p of rows) { const tgt = label.startsWith('reached') ? p.pa0 : p.ca1; const pr = project(p.a0, p.g, p.ca0, tgt, p.age);
    for (const a of Object.keys(pr)) { if (p.a1[a] === undefined) continue; const x = Math.abs(Math.round(pr[a]) - p.a1[a]); e += x; n++; if (x <= 1) ok++; if (J.uncertain.includes(a)) (per[a] ||= [0, 0]), per[a][0] += x, per[a][1]++; } }
  console.log(`${label.padEnd(44)} ${rows.length} players: mean error ${(e / n).toFixed(2)}, within 1: ${(ok / n * 100).toFixed(0)}%   uncertain: ${Object.entries(per).map(([a, [s, c]]) => `${a} ${(s / c).toFixed(2)}`).join(', ')}`);
}
