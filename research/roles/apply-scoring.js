// Writes the fitted in-possession scoring model into roles/fm27.json.
const fs = require('fs');
const file = process.argv[2];
const d = JSON.parse(fs.readFileSync(file, 'utf8'));
const role = n => { const r = d.roles.find(x => x.phase === 'ip' && x.name === n); if (!r) throw new Error(n); return r; };

d._note = "FM27 role definitions: per role and phase, the attributes the game highlights as key and preferable on a player profile (IP: green key, blue preferable; OOP: pink key, violet preferable). Base list: 'FM26: Important Attributes for Every Role' by edgardavids8 on sortitoutsi.net (content 75078, 2025-11-08); IP positions come from the in-game role list at each position (left/right seen on one side, the other assumed mirrored); OOP positions still follow the article's section headings. A role's highlights are the same at every position it is offered at (checked for Winger at ML, MR and AMR, and Playmaking/Inside Winger at MR and AMR). status: confirmed = read from an FM27 screenshot; article = from the article, not yet checked in FM27; incomplete = OOP role, the article lists key attributes only; screenshot = seen in FM27 but missing from the article. 'unnecessary' attributes are not shown in FM27; they come from the article and count against the role (see scoring). moves_to = the position an in-possession role moves into, whose rating the role can use. Attribute names are fm-store's. Scoring is for the in-possession phase only; OOP is not modelled.";

delete d.weights;
const scoring = {
  _note: "In-possession role score, fitted to the order FM27 lists roles in on player profiles (stars are not used: they depend on the viewing club's staff and are not even sorted the same way as the list). score = (key * sum(key attrs) + preferable * sum(preferable attrs) + unnecessary * sum(unnecessary attrs)) / (key * #key + preferable * #preferable) + familiarity.per_point * (familiarity - familiarity.full), where familiarity is the player's rating at the position, or at the role's moves_to position if that is higher. Roles are listed only at positions rated min_position_rating or more. Scores closer than 'close' should be shown as close: the game's order between them is not predictable from attributes. Evidence (2026-11-13, game 27.0.1.0): 181 role lists from a Liverpool save (67 players, scanned 2026-07-13) and 35 from an Aveley save (2030-06-19), compared by Kendall tau between the game's order and the score order. Attributes only (key 3, preferable 1): tau 0.71 Liverpool, 0.72 Aveley. Full model: about 0.83 Liverpool (fitted), 0.80 Aveley (never used for fitting). key 3 beats key 2 (0.74 vs 0.80 on 168 outfield lists). The moves_to rules held on a later round collected after they were chosen (0.67 -> 0.74). Unnecessary as a penalty took centre-back lists from tau 0.15 to 0.8 and goalkeeper lists from 0.44 to 0.85; one weight (-1.5) fits both. Checked and not used: foot ratings, versatility, per-role offsets, False Nine/Second Striker/Wide Forward moving to AMC/ST, weighting non-highlighted attributes. Known gap: at ML/MR the game ranks Winger lower than this score does.",
  phase: 'ip',
  key: 3,
  preferable: 1,
  unnecessary: -1.5,
  familiarity: { per_point: 0.12, full: 20 },
  min_position_rating: 12,
  close: 0.3,
};
// Put scoring right after "game".
const out = {};
for (const [k, v] of Object.entries(d)) { out[k] = v; if (k === 'game') out.scoring = scoring; }

for (const n of ['Inside Forward', 'Inside Winger', 'Playmaking Winger']) role(n).moves_to = 'AMC';
role('Advanced Centre-Back').moves_to = 'DM';
const nngk = role('No-Nonsense Goalkeeper');
if (JSON.stringify(nngk.unnecessary) !== '["eccentricity","passing"]') throw new Error('NNGK unnecessary changed: ' + JSON.stringify(nngk.unnecessary));
nngk.unnecessary = ['passing'];
nngk.source += "; unnecessary is passing only: the article also lists eccentricity, but FM27's order puts this role above Goalkeeper for eccentric keepers (13 keepers, 2026-11-13)";
for (const n of ['Goalkeeper', 'Centre-Back', 'No-Nonsense Centre-Back', 'Wide Centre-Back']) role(n).source += '; unnecessary from the article, supported by FM27 role order (2026-11-13)';
// Keep moves_to next to positions.
out.roles = out.roles.map(r => { if (!r.moves_to) return r; const o = {}; for (const [k, v] of Object.entries(r)) { if (k !== 'moves_to') o[k] = v; if (k === 'positions') o.moves_to = r.moves_to; } return o; });

fs.writeFileSync(file, JSON.stringify(out, null, 2).replace(/\[\n\s+("[^"\n]*",?\n\s+)*"[^"\n]*"\n\s+\]/g, m => '[' + m.slice(1, -1).split(',').map(x => x.trim()).join(', ') + ']') + '\n');
console.log('roles:', out.roles.length, '| moves_to:', out.roles.filter(r => r.moves_to).map(r => `${r.name} -> ${r.moves_to}`).join(', '));
