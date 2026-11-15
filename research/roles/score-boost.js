// Scores every collected role list using only roles/fm27.json's scoring block (nothing hard-coded), and reports tau.
const { DatabaseSync } = require('node:sqlite'); const fs = require('fs');
const F = JSON.parse(fs.readFileSync(__dirname + '/../../roles/fm27.json', 'utf8')); const S = F.scoring; const BOOST = JSON.parse(process.env.BOOST || '{}');
const roles = F.roles.filter(r => r.phase === S.phase);
const FIX = { 'box-to-box playmaker': 'Box-to-Box Playmaker', 'box-to-box midfielder': 'Box-to-Box Midfielder', 'half back': 'Half-Back' };
function roleScore(a, rt, pos, r) {
  const sum = xs => (xs || []).reduce((t, x) => { if (a[x] === undefined) throw new Error('no attribute ' + x); return t + a[x]; }, 0);
  const gk = r.positions.includes('GK'); const bo = Object.entries(BOOST).filter(([x]) => !gk && a[x] !== undefined);
  const base = S.key * sum(r.key) + S.preferable * sum(r.preferable) + S.unnecessary * sum(r.unnecessary), den = S.key * r.key.length + S.preferable * r.preferable.length;
  const inRole = x => r.key.includes(x) ? S.key : r.preferable.includes(x) ? S.preferable : 0;
  const att = (base + bo.reduce((t, [x, w]) => t + (w - inRole(x)) * a[x], 0)) / (den + bo.reduce((t, [x, w]) => t + (w - inRole(x)), 0));
  const fam = Math.max(rt[pos] ?? 1, r.moves_to ? (rt[r.moves_to] ?? 1) : 1);
  return att + S.familiarity.per_point * (fam - S.familiarity.full);
}
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
function run(label, dbFile, cases) {
  const db = new DatabaseSync(dbFile, { readOnly: true }); const ts = []; let listedWrong = 0, closeMiss = 0, misses = 0;
  for (const c of cases) {
    const a = Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(c.uid).map(r => [r.attribute, r.value]));
    const rt = Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid=?').all(c.uid).map(r => [r.position, r.rating]));
    if (c.none) { if ((rt[c.pos] ?? 1) >= S.min_position_rating) listedWrong++; continue; }
    if ((rt[c.pos] ?? 1) < S.min_position_rating) listedWrong++;
    const offered = roles.filter(r => r.positions.includes(c.pos)).map(r => r.name);
    if (JSON.stringify([...offered].sort()) !== JSON.stringify([...c.order].sort())) throw new Error(`${c.who}: file offers ${offered} at ${c.pos}, game showed ${c.order}`);
    const s = Object.fromEntries(c.order.map(n => [n, roleScore(a, rt, c.pos, roles.find(r => r.name === n))]));
    const t = tau(c.order, s); ts.push(t);
    for (let i = 0; i < c.order.length; i++) for (let j = i + 1; j < c.order.length; j++) { const x = s[c.order[i]] - s[c.order[j]]; if (x < 0) { misses++; if (-x < S.close) closeMiss++; } }
  }
  console.log(`${label.padEnd(26)} ${ts.length} lists: mean tau ${(ts.reduce((x, y) => x + y) / ts.length).toFixed(3)}, exact ${ts.filter(t => t === 1).length}; wrongly ordered pairs ${misses}, of which within 'close' ${closeMiss}; listing threshold wrong ${listedWrong}`);
}
const dir = __dirname + '/';
const fromFile = f => JSON.parse(fs.readFileSync(f, 'utf8')).players.filter(p => !p.skipped).flatMap(p => p.positions.map(q => q.no_roles ? { who: p.name, uid: p.uid, pos: q.pos, none: true } : { who: `${p.name} ${q.pos}`, uid: p.uid, pos: q.pos, order: q.roles.map(x => FIX[x.name.toLowerCase()] || x.name) }));
const L = [dir + 'role-orders-liverpool.json', dir + 'role-orders-liverpool-2.json', dir + 'role-orders-liverpool-3.json', dir + 'role-orders-liverpool-gk.json'].flatMap(fromFile);
run('Liverpool (fitted)', (process.env.DB_LIVERPOOL || 'fm-liverpool.db'), L);
const src = fs.readFileSync(__dirname + '/order-test.js', 'utf8');
const ABBR = eval('(' + src.match(/ABBR = (\{[\s\S]*?\});/)[1] + ')');
const AV = eval(src.match(/const CASES = (\[[\s\S]*?\n\])\.map/)[1]).map(k => ({ ...k, who: k.who + ' ' + k.pos, order: typeof k.order === 'string' ? k.order.split(' ').map(a => ABBR[a]) : k.order }));
run('Aveley (held out)', (process.env.DB_AVELEY || 'fm-companion-aveley.db'), AV);
