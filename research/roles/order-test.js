// Tests role-score formulas against the order the game lists roles in (FM27 screenshots, 2026-11-13).
// Usage: node --experimental-sqlite --no-warnings order-test.js <repo dir>
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const path = require('path');
const repo = process.argv[2];
const roles = JSON.parse(fs.readFileSync(path.join(repo, 'roles', 'fm27.json'), 'utf8')).roles.filter(r => r.phase === 'ip');
const db = new DatabaseSync(process.env.DB || path.join(repo, 'fm-companion.db'), { readOnly: true });

ABBR = { IF: 'Inside Forward', PW: 'Playmaking Winger', WF: 'Wide Forward', IW: 'Inside Winger', W: 'Winger', WM: 'Wide Midfielder',
  AM: 'Attacking Midfielder', FR: 'Free Role', AP: 'Advanced Playmaker', ChM: 'Channel Midfielder', SS: 'Second Striker',
  MP: 'Midfield Playmaker', WCM: 'Wide Central Midfielder', CM: 'Central Midfielder', F9: 'False Nine', DLF: 'Deep-Lying Forward',
  ChF: 'Channel Forward', P: 'Poacher', CF: 'Centre Forward', TF: 'Target Forward',
  GK: 'Goalkeeper', NNGK: 'No-Nonsense Goalkeeper', BPGK: 'Ball-Playing Goalkeeper' };
const CASES = [
  { who: 'Kane', uid: 28049320, pos: 'ST', order: ['Deep-Lying Forward', 'Poacher', 'Target Forward', 'False Nine', 'Centre Forward', 'Channel Forward'] },
  { who: 'Mbappe', uid: 85139014, pos: 'AML', order: ['Wide Forward', 'Inside Forward', 'Inside Winger', 'Winger', 'Playmaking Winger'] },
  { who: 'Mbappe', uid: 85139014, pos: 'AMR', order: ['Wide Forward', 'Inside Forward', 'Inside Winger', 'Playmaking Winger', 'Winger'] },
  { who: 'Kvaratskhelia', uid: 59130638, pos: 'AML', order: ['Inside Winger', 'Wide Forward', 'Inside Forward', 'Playmaking Winger', 'Winger'] },
  { who: 'Diomande', uid: 2000311833, pos: 'AML', order: ['Wide Forward', 'Winger', 'Inside Forward', 'Inside Winger', 'Playmaking Winger'] },
  { who: 'Diomande', uid: 2000311833, pos: 'AMR', order: ['Winger', 'Wide Forward', 'Inside Forward', 'Inside Winger', 'Playmaking Winger'] },
  { who: 'Bellingham', uid: 29232937, pos: 'AMC', order: ['Attacking Midfielder', 'Second Striker', 'Free Role', 'Advanced Playmaker', 'Channel Midfielder'] },
  { who: 'Pedri', uid: 67293495, pos: 'MC', order: ['Advanced Playmaker', 'Midfield Playmaker', 'Channel Midfielder', 'Wide Central Midfielder', 'Attacking Midfielder', 'Central Midfielder'] },
  { who: 'Rodri', uid: 67217524, pos: 'DM', order: ['Defensive Midfielder', 'Deep-Lying Playmaker', 'Box-to-Box Playmaker', 'Half-Back', 'Box-to-Box Midfielder'] },
  { who: 'Valente', uid: 37076262, pos: 'ML', order: ['Playmaking Winger', 'Winger', 'Wide Midfielder', 'Inside Winger'] },
  { who: 'Cubarsi', uid: 2000296497, pos: 'DC', order: ['Ball-Playing Centre-Back', 'Advanced Centre-Back', 'Overlapping Centre-Back', 'Centre-Back', 'Wide Centre-Back', 'No-Nonsense Centre-Back'] },
  { who: 'E. Garcia', uid: 28116427, pos: 'DR', order: ['Inside Wing-Back', 'Full-Back', 'Playmaking Wing-Back', 'Inside Full-Back', 'Wing-Back'] },
  { who: 'Hakimi', uid: 67228634, pos: 'WBR', order: ['Advanced Wing-Back', 'Wing-Back', 'Playmaking Wing-Back', 'Inside Wing-Back'] },
  { who: 'Donnarumma', uid: 43252073, pos: 'GK', order: ['Ball-Playing Goalkeeper', 'Goalkeeper', 'No-Nonsense Goalkeeper'] },
  ...[['AMR', 'IF PW WF IW W'], ['AML', 'IF PW IW WF W'], ['ML', 'PW IW WM W'], ['MR', 'PW IW WM W'], ['AMC', 'AM FR AP ChM SS'],
      ['MC', 'AM AP ChM MP WCM CM'], ['ST', 'F9 DLF ChF P CF TF']].map(([pos, o]) => ({ who: 'Olise', uid: 29221846, pos, order: o })),
  ...[['AML', 'IW PW IF WF W'], ['AMR', 'IW PW IF WF W'], ['ST', 'ChF DLF P CF TF F9'], ['AMC', 'AM FR ChM SS AP'],
      ['ML', 'IW PW W WM'], ['MR', 'IW PW W WM']].map(([pos, o]) => ({ who: 'Dembele', uid: 85140178, pos, order: o })),
  ...[['AML', 'IW IF W WF PW'], ['AMR', 'IW IF W WF PW'], ['ML', 'IW W PW WM'], ['MR', 'IW W PW WM']]
      .map(([pos, o]) => ({ who: 'Saka', uid: 28122642, pos, order: o })),
  { who: 'Rose', uid: 2000273300, pos: 'GK', order: 'GK NNGK BPGK', stars: [2.5, 2.5, 2] },
  { who: 'Griffith', uid: 2002133559, pos: 'GK', order: 'NNGK GK BPGK', stars: [2.5, 2.5, 2] },
  { who: 'Booth', uid: 2002194466, pos: 'GK', order: 'NNGK GK BPGK', stars: [0.5, 0.5, 0.5] },
  { who: 'Johnston', uid: 2002133612, pos: 'GK', order: 'NNGK GK BPGK', stars: [2.5, 2.5, 2] },
].map(c => typeof c.order === 'string' ? { ...c, order: c.order.split(' ').map(a => ABBR[a]) } : c);
var ABBR;

const attrsOf = uid => Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?').all(uid).map(r => [r.attribute, r.value]));
const posOf = uid => Object.fromEntries(db.prepare('SELECT position, rating FROM player_position WHERE person_uid = ?').all(uid).map(r => [r.position, r.rating]));

const FORMULAS = {
  'key2 pref1': (a, r) => wavg(a, r, 2, 1),
  'key3 pref1': (a, r) => wavg(a, r, 3, 1),
  'key1 pref1': (a, r) => wavg(a, r, 1, 1),
  'key only': (a, r) => wavg(a, r, 1, 0),
  'key2 pref1 sum (not avg)': (a, r) => r.key.reduce((s, k) => s + 2 * a[k], 0) + r.preferable.reduce((s, k) => s + a[k], 0),
};
function wavg(a, r, wk, wp) {
  const s = r.key.reduce((t, k) => t + wk * a[k], 0) + r.preferable.reduce((t, k) => t + wp * a[k], 0);
  return s / (wk * r.key.length + wp * r.preferable.length);
}
// Kendall tau between the game's order and a score ordering (1 = identical, -1 = reversed).
function tau(order, score) {
  let c = 0, d = 0;
  for (let i = 0; i < order.length; i++) for (let j = i + 1; j < order.length; j++) {
    const diff = score[order[i]] - score[order[j]]; if (diff > 0) c++; else if (diff < 0) d++;
  }
  return (c - d) / (order.length * (order.length - 1) / 2);
}

const totals = {};
for (const c of CASES) {
  const a = attrsOf(c.uid), p = posOf(c.uid);
  const rs = c.order.map(n => { const r = roles.find(x => x.name === n); if (!r) throw new Error(n); return r; });
  console.log(`\n== ${c.who} at ${c.pos} (rating ${p[c.pos]}, feet L${a.left_foot}/R${a.right_foot})`);
  for (const [name, f] of Object.entries(FORMULAS)) {
    const score = Object.fromEntries(rs.map(r => [r.name, f(a, r)]));
    const t = tau(c.order, score);
    (totals[name] ||= []).push(t);
    if (name === 'key3 pref1') console.log('  game order -> ours (k3): ' + c.order.map((n, k) => `${n} ${score[n].toFixed(2)}${c.stars ? ` [${c.stars[k]}*]` : ''}`).join(', '));
    console.log(`  ${name.padEnd(26)} tau ${t.toFixed(2)}${t === 1 ? '  (exact)' : ''}`);
  }
}
console.log('\n== Mean tau over all cases');
for (const [name, ts] of Object.entries(totals)) console.log(`  ${name.padEnd(26)} ${(ts.reduce((x, y) => x + y) / ts.length).toFixed(2)}  exact ${ts.filter(t => t === 1).length}/${ts.length}`);
