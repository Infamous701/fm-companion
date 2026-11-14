const { pairs } = require('./growth-load.js');
const t0 = Date.now();
const P = pairs(process.env.DB_START || 'fm-liverpool.db', process.env.DB_LATER || 'fm-companion-aveley.db');
console.log(`Liverpool ${P.d0} (${P.n0} players), Aveley ${P.d1} (${P.n1}); ${P.years.toFixed(2)} years apart; matched ${P.pairs.length} (same uid and birth date)  [${((Date.now() - t0) / 1000).toFixed(0)}s]`);
const ps = P.pairs;
const q = (a, p) => { const s = [...a].sort((x, y) => x - y); return s[Math.min(s.length - 1, Math.floor(p * s.length))]; };
console.log('\nage in 2026   n      CA change: median [p10..p90]   reached PA (CA1>=PA1-2)   PA same in both saves');
for (const [lo, hi] of [[14, 17], [17, 19], [19, 21], [21, 23], [23, 25], [25, 27], [27, 29], [29, 31], [31, 33], [33, 45]]) {
  const g = ps.filter(p => p.age >= lo && p.age < hi); if (!g.length) continue;
  const d = g.map(p => p.ca1 - p.ca0);
  console.log(`${String(lo).padStart(2)}-${hi - 1}  ${String(g.length).padStart(7)}      ${String(q(d, .5)).padStart(4)} [${q(d, .1)}..${q(d, .9)}]`.padEnd(48) +
    `${(g.filter(p => p.ca1 >= p.pa1 - 2).length / g.length * 100).toFixed(0).padStart(5)}%`.padEnd(26) + `${(g.filter(p => p.pa0 === p.pa1).length / g.length * 100).toFixed(0)}%`);
}
const same = ps.filter(p => p.pa0 === p.pa1).length;
console.log(`\nPA identical in both saves: ${same} of ${ps.length}; best position unchanged: ${ps.filter(p => p.bp === p.bp2).length}`);
console.log(`CA above the 2026 PA in 2030: ${ps.filter(p => p.ca1 > p.pa0).length} (PA can change in-game or differ between saves)`);
