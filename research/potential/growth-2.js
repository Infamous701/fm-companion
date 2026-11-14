const { pairs, ATTRS, GROUP } = require('./growth-load.js');
const P = pairs(process.env.DB_START || 'fm-liverpool.db', process.env.DB_LATER || 'fm-companion-aveley.db').pairs;
const OUT = ATTRS.slice(0, 38), GKA = ['aerial_reach', 'command_of_area', 'communication', 'eccentricity', 'handling', 'kicking', 'one_on_ones', 'punching', 'reflexes', 'rushing_out', 'throwing'];
const HID = ['consistency', 'important_matches', 'injury_proneness', 'versatility', 'dirtiness'];
const short = n => n.replace(/_/g, ' ').replace(/\b(\w{4})\w+/g, '$1');
function table(title, rows, sel, per) {
  console.log(`\n== ${title}: mean change per ${per > 0 ? '+' : ''}${per} CA (players: ${Object.entries(rows).map(([k, v]) => `${k} ${v.length}`).join(', ')})`);
  const keys = Object.keys(rows);
  console.log(''.padEnd(14) + keys.map(k => k.padStart(7)).join(''));
  for (const a of sel) {
    const vals = keys.map(k => { const g = rows[k].filter(p => p.a0[a] !== undefined && p.a1[a] !== undefined); const dca = g.reduce((s, p) => s + (p.ca1 - p.ca0), 0); const da = g.reduce((s, p) => s + (p.a1[a] - p.a0[a]), 0); return dca ? da / dca * per : NaN; });
    console.log(short(a).padEnd(14) + vals.map(v => (Number.isNaN(v) ? '' : v.toFixed(2)).padStart(7)).join(''));
  }
}
const grow = P.filter(p => p.age < 24 && p.ca1 - p.ca0 >= 10 && p.bp === p.bp2);
const byG = {}; for (const p of grow) (byG[GROUP[p.bp]] ||= []).push(p);
const order = ['DC', 'FB', 'DM', 'MC', 'W', 'AMC', 'ST'];
table('Growth, under 24, gained 10+ CA, outfield', Object.fromEntries(order.map(k => [k, byG[k]])), [...OUT, ...HID], 10);
table('Growth, under 24, gained 10+ CA, goalkeepers', { GK: byG.GK }, [...GKA, ...OUT.filter(a => !['crossing', 'dribbling', 'finishing', 'heading', 'long_shots', 'marking', 'tackling', 'off_the_ball', 'corners', 'free_kicks', 'long_throws', 'penalty_taking'].includes(a)), ...HID], 10);
const ages = { '15-17': [15, 18], '18-20': [18, 21], '21-23': [21, 24] };
table('Growth by age (outfield, all positions)', Object.fromEntries(Object.entries(ages).map(([k, [lo, hi]]) => [k, grow.filter(p => p.bp !== 'GK' && p.age >= lo && p.age < hi)])), OUT, 10);
const dec = P.filter(p => p.age >= 29 && p.ca1 - p.ca0 <= -10 && p.bp !== 'GK');
table('Decline, 29+, lost 10+ CA (outfield)', { '29-30': dec.filter(p => p.age < 31), '31+': dec.filter(p => p.age >= 31) }, OUT, -10);
// Ceiling: growth by starting value, players under 24 gaining 10+ CA, outfield, attributes with real growth
console.log('\n== Does growth slow near 20? Mean change of an attribute by its 2026 value (outfield growers, under 24)');
const bins = [[1, 6], [6, 9], [9, 12], [12, 14], [14, 16], [16, 18], [18, 20], [20, 21]];
console.log(''.padEnd(14) + bins.map(([lo, hi]) => `${lo}-${hi - 1}`.padStart(7)).join(''));
for (const a of ['pace', 'acceleration', 'finishing', 'passing', 'decisions', 'composure', 'strength', 'tackling', 'first_touch', 'technique']) {
  console.log(short(a).padEnd(14) + bins.map(([lo, hi]) => { const g = grow.filter(p => p.bp !== 'GK' && p.a0[a] >= lo && p.a0[a] < hi); return g.length < 30 ? ''.padStart(7) : (g.reduce((s, p) => s + p.a1[a] - p.a0[a], 0) / g.length).toFixed(2).padStart(7); }).join(''));
}
