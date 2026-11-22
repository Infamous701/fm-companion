// Golden cases for fm-store::roles: real players from the Liverpool scan, scored by this independent JS version of
// the formula (reads roles/fm27.json). Plus in-game role orders (collected 2026-11-13) that the model reproduces exactly.
const fs = require('fs'); const { DatabaseSync } = require('node:sqlite');
const F = JSON.parse(fs.readFileSync(__dirname + '/../../roles/fm27.json', 'utf8')), S = F.scoring, roles = F.roles.filter(r => r.phase === S.phase);
const ORDER = ['GK', 'DL', 'DC', 'DR', 'WBL', 'WBR', 'DM', 'ML', 'MC', 'MR', 'AML', 'AMC', 'AMR', 'ST'];
const calibrate = (pos, raw) => {
  const c = S.calibration;
  if (!c) return raw;
  const g = c.groups[pos], p = g && c.positions[g];
  if (!p) return raw;
  const lin = (raw - p.intercept) / p.slope;
  if (lin <= c.soft_cap_start) return Math.max(c.min, lin);
  return Math.min(c.max, c.soft_cap_start + (c.max - c.soft_cap_start) * Math.tanh((lin - c.soft_cap_start) / c.soft_cap_width));
};
const score = (a, rt, pos, r) => {
  const sum = xs => (xs || []).reduce((t, x) => t + a[x], 0);
  const att = (S.key * sum(r.key) + S.preferable * sum(r.preferable) + S.unnecessary * sum(r.unnecessary)) / (S.key * r.key.length + S.preferable * r.preferable.length);
  const raw = att + S.familiarity.per_point * (Math.max(rt[pos] ?? 1, r.moves_to ? (rt[r.moves_to] ?? 1) : 1) - S.familiarity.full);
  return calibrate(pos, raw);
};
const db = new DatabaseSync((process.env.DB_LIVERPOOL || 'fm-liverpool.db'), { readOnly: true });
const load = uid => ({
  a: Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid=?').all(uid).map(r => [r.attribute, r.value])),
  rt: Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid=?').all(uid).map(r => [r.position, r.rating])),
  name: db.prepare('SELECT display_name n FROM person WHERE person_uid=?').get(uid).n });
const cases = [];
for (const uid of [28049320, 28122642, 7458500, 43252073, 67228634, 67217524, 2000296497, 2000311833]) {
  const { a, rt, name } = load(uid);
  const positions = ORDER.filter(p => (rt[p] ?? 0) >= S.min_position_rating).sort((x, y) => rt[y] - rt[x]).map(pos => ({ position: pos, rating: rt[pos],
    roles: roles.filter(r => r.positions.includes(pos)).map(r => ({ name: r.name, score: score(a, rt, pos, r) })).sort((x, y) => y.score - x.score) }));
  let best = null; for (const p of positions) for (const r of p.roles) if (!best || r.score > best.score) best = { name: r.name, position: p.position, score: r.score };
  cases.push({ player: name, attributes: a, ratings: rt, expected: { positions, best } });
}
// In-game orders the model reproduces exactly (a regression guard, not an accuracy claim: the model gets about 95 of 181 lists exactly right).
const FIX = { 'box-to-box playmaker': 'Box-to-Box Playmaker', 'box-to-box midfielder': 'Box-to-Box Midfielder', 'half back': 'Half-Back' };
const dir = __dirname + '/', game = [];
for (const f of ['role-orders-liverpool.json', 'role-orders-liverpool-2.json', 'role-orders-liverpool-gk.json'].map(x => dir + x)) {
  for (const p of JSON.parse(fs.readFileSync(f, 'utf8')).players.filter(p => !p.skipped)) for (const q of p.positions.filter(q => !q.no_roles)) {
    const order = q.roles.map(x => FIX[x.name.toLowerCase()] || x.name), { a, rt } = load(p.uid);
    if ((rt[q.pos] ?? 0) < S.min_position_rating) continue;
    const mine = roles.filter(r => r.positions.includes(q.pos)).map(r => [r.name, score(a, rt, q.pos, r)]).sort((x, y) => y[1] - x[1]).map(x => x[0]);
    if (JSON.stringify(mine) === JSON.stringify(order)) game.push({ player: p.name, position: q.pos, order, attributes: a, ratings: rt });
  }
}
// Spread over positions: at most 2 per position.
const picked = ORDER.flatMap(pos => game.filter(g => g.position === pos).slice(0, 2));
fs.writeFileSync(__dirname + '/../../crates/fm-store/tests/fixtures/roles_golden.json', JSON.stringify({
  _note: 'Inputs from the FM27 Liverpool scan (2026-07-13). cases: expected values from an independent JS implementation of the formula in roles/fm27.json. game_orders: in-game IP role orders (2026-11-13) that the model reproduces exactly, as a regression guard.',
  cases, game_orders: picked }, null, 1) + '\n');
console.log(cases.map(c => `${c.player}: best ${c.expected.best.name} (${c.expected.best.position}) ${c.expected.best.score.toFixed(2)}`).join('\n'));
console.log(`game orders reproduced exactly: ${game.length} found, ${picked.length} kept: ` + picked.map(g => `${g.player} ${g.position}`).join(', '));
