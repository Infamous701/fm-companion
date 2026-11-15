// Merges the parsed sortitoutsi article (FM26) with the FM27 screenshot transcriptions into roles/fm27.json.
// Usage: node merge-roles.js <sio.json> <roles/fm27.json>   (rewrites the second file)
const fs = require('fs');
const article = JSON.parse(fs.readFileSync(process.argv[2], 'utf8').replace(/^﻿/, ''));
const outPath = process.argv[3];
const current = JSON.parse(fs.readFileSync(outPath, 'utf8'));

const SECTION_POSITIONS = {
  '[GK] GOALKEEPER': ['GK'],
  '[D] Defender Centre': ['DC'],
  '[D] Defender Right/ Left': ['DL', 'DR'],
  '[D/ WB] Defender/ Wing-Back (Right/ Left)': ['DL', 'DR', 'WBL', 'WBR'],
  '[WB] Wing-Back (Right/ Left)': ['WBL', 'WBR'],
  '[DM] Defensive Midfielder': ['DM'],
  '[M] Midfielder (Centre)': ['MC'],
  '[M] Midfielder (Right/ Left)': ['ML', 'MR'],
  '[M/ AM] Midfielder/ Attacking Midfielder (Right/ Left)': ['ML', 'MR', 'AML', 'AMR'],
  '[M/ AM] Midfielder/ Attacking Midfielder (Centre)': ['MC', 'AMC'],
  '[AM] Attacking Midfielder (Centre)': ['AMC'],
  '[AM] Attacking Midfielder (Right/ Left)': ['AML', 'AMR'],
  '[ST] Striker (Centre)': ['ST'],
};
const same = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());
const shots = current.roles;

const roles = article.map(a => {
  const positions = SECTION_POSITIONS[a.section];
  if (!positions) throw new Error(`unmapped section ${a.section}`);
  const shot = shots.find(s => s.name === a.name && s.phase === a.phase);
  const r = { name: a.name, phase: a.phase, positions, key: a.key, preferable: a.preferable };
  if (a.unnecessary.length) r.unnecessary = a.unnecessary;
  if (shot) {
    if (!same(shot.key, a.key) || !same(shot.preferable, a.preferable)) throw new Error(`mismatch ${a.name}`);
    r.status = 'confirmed';
    r.source = `sortitoutsi FM26; matches FM27 screenshot (${shot.source})`;
  } else if (a.phase === 'oop') {
    r.status = 'incomplete';
    r.source = 'sortitoutsi FM26 (key attributes only, no preferable)';
  } else {
    r.status = 'article';
    r.source = 'sortitoutsi FM26';
  }
  const overlap = a.key.filter(k => a.preferable.includes(k));
  if (overlap.length) r._check = `listed as both key and preferable in the article: ${overlap.join(', ')}`;
  return r;
});

// Screenshot-only roles (not in the article), placed after the last role of their phase sharing a position.
for (const s of shots) {
  if (article.some(a => a.name === s.name && a.phase === s.phase)) continue;
  const positions = s.seen_at;
  const r = { name: s.name, phase: s.phase, positions, key: s.key, preferable: s.preferable,
    status: 'screenshot', source: `FM27 screenshot (${s.source}); not in the FM26 article`,
    _check: `positions: seen at ${positions.join(', ')} only` };
  let at = -1;
  roles.forEach((x, i) => { if (x.phase === s.phase && x.positions.some(p => positions.includes(p))) at = i; });
  roles.splice(at + 1, 0, r);
}

const out = {
  _note: "FM27 role definitions: per role and phase, the attributes the game highlights as key and preferable on a player profile (IP: green key, blue preferable; OOP: pink key, violet preferable). Base list: 'FM26: Important Attributes for Every Role' by edgardavids8 on sortitoutsi.net (content 75078, 2025-11-08); positions follow the article's section headings. status: confirmed = article matches an FM27 screenshot; article = from the article, not yet checked in FM27; incomplete = OOP role, the article lists key attributes only; screenshot = seen in FM27 but missing from the article. 'unnecessary' is kept from the article but not used. Attribute names are fm-store's. Not yet used by any code.",
  game: 'fm27',
  weights: { key: 2, preferable: 1 },
  roles,
};
fs.writeFileSync(outPath, JSON.stringify(out, null, 2).replace(/\[\n\s+("[^"\n]*",?\n\s+)*"[^"\n]*"\n\s+\]/g, m => '[' + m.slice(1, -1).split(',').map(x => x.trim()).join(', ') + ']') + '\n');
const count = k => roles.filter(r => r.status === k).length;
console.log(`${roles.length} roles: ${count('confirmed')} confirmed, ${count('article')} article, ${count('incomplete')} incomplete, ${count('screenshot')} screenshot-only`);
