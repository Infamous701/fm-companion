// Tests a side-foot term on top of key3/pref1, using the wide-position role orders only.
// Wide/crossing roles use the touchline-side foot (left foot at L positions); inverted roles use the other foot.
const path = require('path');
const { DatabaseSync } = require('node:sqlite');
const fs = require('fs');
const repo = process.argv[2];
const roles = JSON.parse(fs.readFileSync(path.join(repo, 'roles', 'fm27.json'), 'utf8')).roles.filter(r => r.phase === 'ip');
const db = new DatabaseSync(path.join(repo, 'fm-companion.db'), { readOnly: true });
const W = ['Winger', 'Wide Midfielder', 'Wide Forward'], I = ['Inside Forward', 'Inside Winger'];
const CASES = [
  ['Mbappe', 85139014, 'AML', ['Wide Forward', 'Inside Forward', 'Inside Winger', 'Winger', 'Playmaking Winger']],
  ['Mbappe', 85139014, 'AMR', ['Wide Forward', 'Inside Forward', 'Inside Winger', 'Playmaking Winger', 'Winger']],
  ['Kvaratskhelia', 59130638, 'AML', ['Inside Winger', 'Wide Forward', 'Inside Forward', 'Playmaking Winger', 'Winger']],
  ['Diomande', 2000311833, 'AML', ['Wide Forward', 'Winger', 'Inside Forward', 'Inside Winger', 'Playmaking Winger']],
  ['Diomande', 2000311833, 'AMR', ['Winger', 'Wide Forward', 'Inside Forward', 'Inside Winger', 'Playmaking Winger']],
  ['Valente', 37076262, 'ML', ['Playmaking Winger', 'Winger', 'Wide Midfielder', 'Inside Winger']],
];
const attrsOf = uid => Object.fromEntries(db.prepare('SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?').all(uid).map(r => [r.attribute, r.value]));
const base = (a, r) => (r.key.reduce((t, k) => t + 3 * a[k], 0) + r.preferable.reduce((t, k) => t + a[k], 0)) / (3 * r.key.length + r.preferable.length);
const tau = (o, s) => { let c = 0, d = 0; for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const x = s[o[i]] - s[o[j]]; if (x > 0) c++; else if (x < 0) d++; } return (c - d) / (o.length * (o.length - 1) / 2); };
for (const variant of ['wide: side foot, inverted: other foot', 'wide: other foot, inverted: side foot']) {
  for (const beta of [0, 0.02, 0.05, 0.1, 0.2]) {
    const ts = CASES.map(([who, uid, pos, order]) => {
      const a = attrsOf(uid), left = pos.endsWith('L');
      const side = left ? a.left_foot : a.right_foot, other = left ? a.right_foot : a.left_foot;
      const flip = variant.startsWith('wide: other');
      const s = Object.fromEntries(order.map(n => { const r = roles.find(x => x.name === n);
        let f = 0; if (W.includes(n)) f = flip ? other : side; else if (I.includes(n)) f = flip ? side : other; else f = 15;
        return [n, base(a, r) + beta * (f - 15)]; }));
      return tau(order, s);
    });
    console.log(`${variant.padEnd(40)} beta ${String(beta).padEnd(4)} mean tau ${(ts.reduce((x, y) => x + y) / ts.length).toFixed(2)}  [${ts.map(t => t.toFixed(1)).join(' ')}]`);
  }
}
