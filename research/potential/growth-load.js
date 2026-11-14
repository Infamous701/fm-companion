// Shared loader for step 2: the same players (by uid) in the Liverpool save (2026-07-13) and the Aveley save (2030-06-19).
const { DatabaseSync } = require('node:sqlite');
const ATTRS = ['crossing', 'dribbling', 'finishing', 'first_touch', 'heading', 'long_shots', 'marking', 'passing', 'tackling', 'technique',
  'corners', 'free_kicks', 'long_throws', 'penalty_taking', 'aggression', 'anticipation', 'bravery', 'composure', 'concentration', 'decisions',
  'determination', 'flair', 'leadership', 'off_the_ball', 'positioning', 'teamwork', 'vision', 'work_rate', 'acceleration', 'agility', 'balance',
  'jumping_reach', 'natural_fitness', 'pace', 'stamina', 'strength', 'left_foot', 'right_foot',
  'aerial_reach', 'command_of_area', 'communication', 'eccentricity', 'handling', 'kicking', 'one_on_ones', 'punching', 'reflexes', 'rushing_out', 'throwing',
  'consistency', 'important_matches', 'injury_proneness', 'versatility', 'dirtiness'];
function load(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  const date = db.prepare('SELECT MAX(game_date) d FROM scan').get().d;
  const ps = new Map(db.prepare(`SELECT p.person_uid uid, p.current_ability ca, p.potential_ability pa, p.best_position bp, pe.birth_date bd, pe.display_name name
    FROM player p JOIN person pe ON pe.person_uid = p.person_uid`).all().map(p => [p.uid, { ...p, a: {}, pos: {} }]));
  const id2name = new Map(db.prepare('SELECT attribute_id id, name FROM attribute WHERE attribute_id <= 54').all().map(r => [r.id, r.name]));
  for (const r of db.prepare('SELECT person_uid, attribute_id, value FROM player_attribute WHERE attribute_id <= 54').all()) {
    const p = ps.get(r.person_uid); if (p) p.a[id2name.get(r.attribute_id)] = r.value;
  }
  for (const r of db.prepare('SELECT person_uid, position, rating FROM player_position').all()) { const p = ps.get(r.person_uid); if (p) p.pos[r.position] = r.rating; }
  return { date, ps };
}
function pairs(lvFile, avFile) {
  const L = load(lvFile), V = load(avFile);
  const years = (Date.parse(V.date) - Date.parse(L.date)) / 3.15576e10;
  const out = [];
  for (const [uid, a] of L.ps) {
    const b = V.ps.get(uid); if (!b || a.bd !== b.bd) continue; // same person: same birth date
    out.push({ uid, name: a.name, age: (Date.parse(L.date) - Date.parse(a.bd)) / 3.15576e10, bp: a.bp, bp2: b.bp, ca0: a.ca, ca1: b.ca, pa0: a.pa, pa1: b.pa, a0: a.a, a1: b.a, pos0: a.pos, pos1: b.pos });
  }
  return { pairs: out, years, d0: L.date, d1: V.date, n0: L.ps.size, n1: V.ps.size };
}
const GROUP = { GK: 'GK', DC: 'DC', DL: 'FB', DR: 'FB', WBL: 'FB', WBR: 'FB', DM: 'DM', MC: 'MC', ML: 'W', MR: 'W', AML: 'W', AMR: 'W', AMC: 'AMC', ST: 'ST' };
module.exports = { pairs, ATTRS, GROUP };
