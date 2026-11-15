// Goalkeepers: which unnecessary attributes, and what weight, fit the game's GK role order?
const { DatabaseSync } = require('node:sqlite'); const fs = require('fs');
const R = JSON.parse(fs.readFileSync(__dirname + '/../../roles/fm27.json', 'utf8')).roles.filter(r => r.phase === 'ip' && r.positions.includes('GK'));
const get = (db, uid) => Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(uid).map(r => [r.attribute, r.value]));
const lv = new DatabaseSync((process.env.DB_LIVERPOOL || 'fm-liverpool.db'), { readOnly: true }), avdb = new DatabaseSync((process.env.DB_AVELEY || 'fm-companion-aveley.db'), { readOnly: true });
const L = JSON.parse(fs.readFileSync(__dirname + '/role-orders-liverpool-gk.json', 'utf8')).players.map(p => ({ who: p.name, a: get(lv, p.uid), order: p.positions[0].roles.map(x => x.name) }));
const G = 'Goalkeeper', N = 'No-Nonsense Goalkeeper', B = 'Ball-Playing Goalkeeper';
const A = [['Rose', 2000273300, [G, N, B]], ['Griffith', 2002133559, [N, G, B]], ['Booth', 2002194466, [N, G, B]], ['Johnston', 2002133612, [N, G, B]], ['Donnarumma', 43252073, [B, G, N]]]
  .map(([who, uid, order]) => ({ who, a: get(avdb, uid), order }));
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
const score = (a, r, un, k) => (r.key.reduce((t, x) => t + 3 * a[x], 0) + r.preferable.reduce((t, x) => t + a[x], 0) - k * (un[r.name] || []).reduce((t, x) => t + a[x], 0)) / (3 * r.key.length + r.preferable.length);
const ev = (cs, un, k) => { const ts = cs.map(c => tau(c.order, Object.fromEntries(R.map(r => [r.name, score(c.a, r, un, k)])))); return [ts.reduce((x, y) => x + y) / ts.length, ts.filter(t => t === 1).length, ts]; };
const opts = [[], ['eccentricity'], ['passing'], ['eccentricity', 'passing']];
const rows = [];
for (const g of opts.slice(0, 2)) for (const n of opts) for (const k of [0, 0.5, 1, 1.5, 2, 3, 4]) {
  const un = { [G]: g, [N]: n }; const [m, e] = ev(L, un, k); const [ma, ea] = ev(A, un, k);
  rows.push({ label: `GK [${g.join(',')}] NNGK [${n.join(',')}] k ${k}`, m, e, ma, ea });
}
rows.sort((x, y) => y.m - x.m || y.ma - x.ma);
const art = rows.filter(r => /GK \[eccentricity\] NNGK \[eccentricity,passing\] k (1|2)$/.test(r.label) || /k 0$/.test(r.label)).slice(0, 3);
for (const r of [...rows.slice(0, 8), { label: '--- the article (and current file):' }, ...art]) console.log(r.m === undefined ? r.label : `${r.label.padEnd(48)} Liverpool ${r.m.toFixed(2)} exact ${r.e}/${L.length}   Aveley ${r.ma.toFixed(2)} exact ${r.ea}/${A.length}`);
const best = { [G]: ['eccentricity'], [N]: ['passing'] };
for (const k of [3]) { const [, , ts] = ev(L, best, k); console.log(`\nGK [eccentricity], NNGK [passing], k ${k}, misses: ` + L.map((c, i) => [c, ts[i]]).filter(([, t]) => t < 1).map(([c, t]) => `${c.who} ${t.toFixed(2)} (game ${c.order.map(n => n.split(' ').map(w => w[0]).join('')).join('>')}, ours ${Object.entries(Object.fromEntries(R.map(r => [r.name, score(c.a, r, best, k)]))).sort((x, y) => y[1] - x[1]).map(([n, s]) => n.split(' ').map(w => w[0]).join('') + ' ' + s.toFixed(2)).join(' > ')})`).join('; ')); }
