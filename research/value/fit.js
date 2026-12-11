// Value estimate for players who are not for sale (docs/value.md).
//
//   node --experimental-sqlite --no-warnings --max-old-space-size=12288 fit.js [--model out.json] [--golden out.json] <source>...
//   node --experimental-sqlite --no-warnings fit.js --export <rows.json> <scan.db>
//
// A source is a scanned database (read-only; its latest scan) or a file of rows written by --export, which keeps a
// save's rows for later fits once the database has moved on to another save. Fitting on several saves keeps the model
// from learning one save's habits (docs/value.md, "More than one save"). Gradient-boosted regression trees on
// log(value), fitted on every player the game gives a value (not those not for sale). Prints the error on players at
// held-out clubs (fitted on the other half) and on not-for-sale players who had a value earlier in their save, then
// fits on everyone and writes the model and a few golden rows for crates/fm-store/tests/value.rs.
"use strict";
const fs = require("fs");
const { DatabaseSync } = require("node:sqlite");

const args = process.argv.slice(2);
const flag = (name) => { const i = args.indexOf(name); return i < 0 ? undefined : args.splice(i, 2)[1]; };
const outModel = flag("--model"), outGolden = flag("--golden"), exportTo = flag("--export");
const sources = args;
if (!sources.length) throw new Error("usage: fit.js [--model out.json] [--golden out.json] [--export rows.json] <scan.db | rows.json>...");

// Must match FEATURE_SQL in crates/fm-store/src/value.rs (the same columns, in the same order).
const FEATS = ["ca", "pa", "age", "wage", "wrep", "crep", "hrep", "trep", "lrep", "yrs", "ttype", "fem", "onloan", "listed",
  "clevel", "cavg", "cbal", "ctb", "cpro", "pos", "caps", "morale",
  "apps0", "min0", "g0", "a0", "rat0", "apps1", "min1", "g1", "a1", "pom1", "rat1"];
const POS = { GK: 0, DC: 1, DR: 2, DL: 2, WBR: 2, WBL: 2, DM: 3, MC: 4, MR: 5, ML: 5, AMR: 5, AML: 5, AMC: 6, ST: 7 };

const SQL = `
WITH today AS (SELECT game_date d FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1),
ss AS (
  SELECT person_uid,
    SUM(CASE WHEN ago = 0 THEN starts + subs END) apps0, SUM(CASE WHEN ago = 0 THEN minutes END) min0,
    SUM(CASE WHEN ago = 0 THEN goals END) g0, SUM(CASE WHEN ago = 0 THEN assists END) a0,
    SUM(CASE WHEN ago = 0 THEN rating_sum END) * 1.0 / NULLIF(SUM(CASE WHEN ago = 0 THEN rated_apps END) * 10, 0) rat0,
    SUM(CASE WHEN ago = 1 THEN starts + subs END) apps1, SUM(CASE WHEN ago = 1 THEN minutes END) min1,
    SUM(CASE WHEN ago = 1 THEN goals END) g1, SUM(CASE WHEN ago = 1 THEN assists END) a1,
    SUM(CASE WHEN ago = 1 THEN player_of_match END) pom1,
    SUM(CASE WHEN ago = 1 THEN rating_sum END) * 1.0 / NULLIF(SUM(CASE WHEN ago = 1 THEN rated_apps END) * 10, 0) rat1
  FROM player_season_stats GROUP BY person_uid)
SELECT pl.person_uid uid, pl.value, co.not_for_sale nfs, co.club_uid club,
  pl.current_ability ca, pl.potential_ability pa,
  (julianday((SELECT d FROM today)) - julianday(pe.birth_date)) / 365.25 age,
  co.weekly_wage wage, pl.world_reputation wrep, pl.current_reputation crep, pl.home_reputation hrep,
  t.reputation trep, comp.reputation lrep,
  (julianday(co.expires_on) - julianday((SELECT d FROM today))) / 365.25 yrs,
  t.team_type ttype, pe.is_female fem, co.loan_from_club_uid IS NOT NULL onloan, co.transfer_listed listed,
  cl.reputation_level clevel, cl.first_team_avg_ca cavg, cl.balance cbal, cl.transfer_budget ctb,
  cl.professional_status cpro, pl.best_position pos, pe.intl_caps caps, pl.morale morale,
  ss.apps0, ss.min0, ss.g0, ss.a0, ss.rat0, ss.apps1, ss.min1, ss.g1, ss.a1, ss.pom1, ss.rat1
FROM player pl JOIN person pe ON pe.person_uid = pl.person_uid
LEFT JOIN contract co ON co.person_uid = pl.person_uid
LEFT JOIN team t ON t.team_id = co.team_id
LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
LEFT JOIN club cl ON cl.club_uid = co.club_uid
LEFT JOIN ss ON ss.person_uid = pl.person_uid
WHERE pe.birth_date IS NOT NULL AND pe.birth_date <> '1900-01-01'`;

// A missing value (no contract, no club details, no games) is -1, below every real value.
const fx = (r) => FEATS.map((k) => {
  const v = k === "pos" ? POS[r.pos] : r[k];
  return v == null ? -1 : Number(v);
});

// 256 bins: with 64, the top bin of ability and of reputation held everyone from about CA 150 up, so the trees could
// not tell a CA 155 player from a CA 195 one (docs/value.md, "The very best players").
const DEPTH = 5, TREES = 300, LR = 0.1, MIN_LEAF = 40, BINS = 256;

function train(data) {
  const X = data.map(fx), y = data.map((r) => Math.log(r.value));
  const edges = FEATS.map((_, j) => {
    const v = X.map((x) => x[j]).sort((a, b) => a - b), e = [];
    for (let b = 1; b < BINS; b++) { const q = v[Math.floor((b * v.length) / BINS)]; if (!e.length || q > e[e.length - 1]) e.push(q); }
    return e;
  });
  const bin = (j, x) => { const e = edges[j]; let lo = 0, hi = e.length; while (lo < hi) { const m = (lo + hi) >> 1; if (x > e[m]) lo = m + 1; else hi = m; } return lo; };
  const B = X.map((x) => x.map((v, j) => bin(j, v)));
  const base = y.reduce((a, b) => a + b) / y.length;
  const pred = new Float64Array(y.length).fill(base);
  const trees = [];
  const build = (idx, depth, res) => {
    const sum = idx.reduce((s, i) => s + res[i], 0);
    const leaf = { v: +((LR * sum) / idx.length).toFixed(5) };
    if (depth === 0 || idx.length < 2 * MIN_LEAF) return leaf;
    let best = null;
    for (let j = 0; j < FEATS.length; j++) {
      const nb = edges[j].length + 1, s = new Float64Array(nb), c = new Int32Array(nb);
      for (const i of idx) { const b = B[i][j]; s[b] += res[i]; c[b]++; }
      let ls = 0, lc = 0;
      for (let b = 0; b < nb - 1; b++) {
        ls += s[b]; lc += c[b];
        const rc = idx.length - lc;
        if (lc < MIN_LEAF || rc < MIN_LEAF) continue;
        const gain = (ls * ls) / lc + (sum - ls) ** 2 / rc;
        if (!best || gain > best.gain) best = { gain, j, b };
      }
    }
    if (!best) return leaf;
    const L = [], R = [];
    for (const i of idx) (B[i][best.j] <= best.b ? L : R).push(i);
    return { f: best.j, t: edges[best.j][best.b], l: build(L, depth - 1, res), r: build(R, depth - 1, res) };
  };
  const all = [...Array(y.length).keys()];
  for (let t = 0; t < TREES; t++) {
    const res = y.map((v, i) => v - pred[i]);
    const tree = build(all, DEPTH, res);
    trees.push(tree);
    for (let i = 0; i < y.length; i++) pred[i] += evalTree(tree, X[i]);
  }
  return { base: +base.toFixed(5), trees };
}
function evalTree(n, x) { while (n.f !== undefined) n = x[n.f] <= n.t ? n.l : n.r; return n.v; }
// The top correction (top in value.rs): trees cannot follow the game's value up the last few dozen points of
// ability, where there are only a handful of men to learn from, so a man above top.from CA adds top.per_ca per point
// to ln(value). Women do not show the gap.
const topShift = (m, r) => (m.top && !r.fem ? m.top.per_ca * Math.max(0, r.ca - m.top.from) : 0);
const predict = (m, r) => { const x = fx(r); let s = m.base; for (const t of m.trees) s += evalTree(t, x); return Math.exp(s + topShift(m, r)); };

function report(label, pairs) {
  if (!pairs.length) return;
  const e = pairs.map(([p, v]) => Math.abs(Math.log(p / v))).sort((a, b) => a - b);
  const q = (p) => Math.exp(e[Math.floor(p * e.length)]).toFixed(2);
  const w = (f) => ((100 * e.filter((v) => v <= Math.log(f)).length) / e.length).toFixed(1);
  console.log(`${label.padEnd(30)} n=${String(pairs.length).padStart(6)}  median x${q(0.5)}  p80 x${q(0.8)}  within 1.5x ${w(1.5)}%  within 2x ${w(2)}%`);
}

// The rows of every source. A database gives its latest scan, each not-for-sale player carrying `past`, the last value
// the game gave him earlier in that save (the honest check of the estimate); an exported file gives the rows as they
// were. `src` tells the saves apart: clubs, the club correction and the top trim are per save.
function load(path, src) {
  if (path.endsWith(".json")) return JSON.parse(fs.readFileSync(path, "utf8")).map((r) => ({ ...r, src }));
  const db = new DatabaseSync(path, { readOnly: true });
  const rows = db.prepare(SQL).all();
  const save = db.prepare("SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1").get().save_id;
  const past = new Map(db.prepare(`
    SELECT ps.person_uid uid, ps.value v FROM person_snapshot ps JOIN scan s ON s.scan_id = ps.scan_id
    WHERE s.save_id = ? AND ps.value > 0 AND s.scan_id = (
      SELECT MAX(s2.scan_id) FROM person_snapshot p2 JOIN scan s2 ON s2.scan_id = p2.scan_id
      WHERE p2.person_uid = ps.person_uid AND s2.save_id = ? AND p2.value > 0)`).all(save, save).map((r) => [r.uid, r.v]));
  for (const r of rows) if (r.nfs && past.has(r.uid)) r.past = past.get(r.uid);
  return rows.map((r) => ({ ...r, src }));
}
const rows = sources.flatMap((p, i) => load(p, i));
if (exportTo) {
  fs.writeFileSync(exportTo, JSON.stringify(rows.map(({ src, ...r }) => r)));
  console.log(`wrote ${exportTo} (${rows.length} rows)`);
  process.exit(0);
}
const valued = rows.filter((r) => r.value > 0 && !r.nfs);
for (const r of rows) r.ck = r.club == null ? null : `${r.src}:${r.club}`;
sources.forEach((p, i) => console.log(`${p}: ${rows.filter((r) => r.src === i).length} players, ` +
  `${valued.filter((r) => r.src === i).length} with a value, ${rows.filter((r) => r.src === i && r.nfs).length} not for sale`));

// 1. Held out by club: fit on half the clubs, test on the other half.
const held = (r) => (Math.imul((r.club ?? r.uid) | 0, 2654435761) >>> 16) % 2 === 1;
const half = train(valued.filter((r) => !held(r)));
const test = valued.filter(held);
// The top correction's slope, fitted on cross-fitted predictions (each half of the clubs predicted by the trees of the
// other half), men above TOP_FROM only: least squares of the gap ln(game) - ln(trees) on (CA - TOP_FROM).
const TOP_FROM = 165;
const other = train(test);
let num = 0, den = 0;
for (const r of valued) {
  if (r.fem || r.ca <= TOP_FROM) continue;
  const d = r.ca - TOP_FROM;
  num += Math.log(r.value / predict(held(r) ? half : other, r)) * d; den += d * d;
}
const top = { from: TOP_FROM, per_ca: +(num / den).toFixed(5) };
console.log(`top correction: +${top.per_ca} per CA point above ${TOP_FROM} (men)`);
// The top trim (top_trim in value.rs): from TRIM_KNEE of the game's top value in the scan (per save), the excess
// grows at TRIM_SLOPE; no cap (docs/value.md, "The very best players").
const TRIM_KNEE = 0.5, TRIM_SLOPE = 0.7;
const tops = new Map();
for (const r of valued) tops.set(r.src, Math.max(tops.get(r.src) || 0, r.value));
const capped = (v, r) => { const knee = TRIM_KNEE * tops.get(r.src); return v <= knee ? v : knee + (v - knee) * TRIM_SLOPE; };
for (const [a, b] of [[160, 170], [170, 180], [180, 201]])
  report(`  men CA ${a}-${b - 1}, trees only`, test.filter((r) => !r.fem && r.ca >= a && r.ca < b).map((r) => [predict(half, r), r.value]));
half.top = top;
for (const [a, b] of [[160, 170], [170, 180], [180, 201]])
  report(`  men CA ${a}-${b - 1}, top-corrected`, test.filter((r) => !r.fem && r.ca >= a && r.ca < b).map((r) => [capped(predict(half, r), r), r.value]));
report("held-out clubs", test.map((r) => [predict(half, r), r.value]));
for (const [a, b] of [[0, 80], [80, 110], [110, 140], [140, 170], [170, 201]])
  report(`  CA ${a}-${b - 1}`, test.filter((r) => r.ca >= a && r.ca < b).map((r) => [predict(half, r), r.value]));

// The club correction (CLUB_SHRINK and club_corrections in crates/fm-store/src/value.rs): the median gap ln(game) -
// ln(model) over the club's other valued first-team players, times n / (n + CLUB_SHRINK). Each test player is left
// out of his own club's correction.
const CLUB_SHRINK = 2;
const median = (a) => { const s = [...a].sort((x, y) => x - y), n = s.length; return n % 2 ? s[n >> 1] : (s[n / 2 - 1] + s[n / 2]) / 2; };
function clubShift(mates, r) {
  const o = mates.filter((x) => x !== r && x.ttype === 0);
  return o.length ? median(o.map((x) => x.gap)) * o.length / (o.length + CLUB_SHRINK) : 0;
}
const byClub = (list) => { const m = new Map(); for (const r of list) if (r.ck != null) (m.get(r.ck) || m.set(r.ck, []).get(r.ck)).push(r); return m; };
for (const r of test) r.gap = Math.log(r.value / predict(half, r));
const testClubs = byClub(test);
const corrected = (r) => capped(predict(half, r) * Math.exp(clubShift(testClubs.get(r.ck) || [], r)), r);
report("held-out, club-corrected", test.map((r) => [corrected(r), r.value]));
sources.forEach((p, i) => report(`  save ${i + 1}`, test.filter((r) => r.src === i).map((r) => [corrected(r), r.value])));
const veterans = test.filter((r) => r.ttype === 0 && r.age >= 29 && !r.onloan);
report("  first team 29+", veterans.map((r) => [predict(half, r), r.value]));
report("  first team 29+, corrected", veterans.map((r) => [corrected(r), r.value]));
sources.forEach((p, i) => report(`    save ${i + 1}`, veterans.filter((r) => r.src === i).map((r) => [corrected(r), r.value])));
const young = test.filter((r) => r.ttype === 0 && r.age < 22 && r.ca >= 150 && !r.fem);
report("  men 21 and under, CA 150+", young.map((r) => [corrected(r), r.value]));
// The range's width by ability (rangeFactor in app/src/lib/valueEstimate.ts): the factor that holds two in three of
// the corrected first-team players (not on loan) in each band, with the median bias.
console.log("range width by ability, first team, corrected: bias, x that holds 68%");
const ftTest = test.filter((r) => r.ttype === 0 && !r.onloan);
for (const [a, b] of [[0, 100], [100, 130], [130, 150], [150, 165], [165, 175], [175, 201]]) {
  const s = ftTest.filter((r) => r.ca >= a && r.ca < b), g = s.map((r) => Math.log(r.value / corrected(r)));
  const e = g.map(Math.abs).sort((x, y) => x - y);
  console.log(`  CA ${String(a).padStart(3)}-${b - 1}  n=${String(s.length).padStart(6)}  bias x${Math.exp(median(g)).toFixed(2)}  68% within x${Math.exp(e[Math.floor(0.68 * e.length)]).toFixed(2)}`);
}

// 2. Not for sale now, with a value earlier in the same save (the game's own figure, up to a few months old).
const nfsPast = rows.filter((r) => r.nfs && r.past > 0);

// 3. The model: fitted on every player with a value.
const model = train(valued);
model.top = top;
report("not for sale, past value", nfsPast.map((r) => [predict(model, r), r.past]));
// as the app does it: the full model, corrected by the club's valued first-team players
for (const r of valued) r.gap = Math.log(r.value / predict(model, r));
const allClubs = byClub(valued);
report("  club-corrected", nfsPast.map((r) => [capped(predict(model, r) * Math.exp(clubShift(allClubs.get(r.ck) || [], r)), r), r.past]));

if (outModel) {
  const out = {
    _note: "Value estimate for players who are not for sale: gradient-boosted regression trees on ln(value in pounds). " +
      "Written by research/value/fit.js; method and accuracy in docs/value.md. A missing input is -1. Tree nodes are " +
      "{f, t, l, r} (feature index, go left when value <= t) or {v} (a leaf, added to the sum). top: a man above top.from " +
      "CA adds top.per_ca per point to the sum.",
    features: FEATS, positions: POS, base: model.base, top, trees: model.trees,
  };
  fs.writeFileSync(outModel, JSON.stringify(out));
  console.log(`wrote ${outModel} (${(fs.statSync(outModel).size / 1024).toFixed(0)} KB)`);
}
if (outGolden) {
  // a spread of not-for-sale players, by ability
  const nfs = rows.filter((r) => r.nfs).sort((a, b) => a.ca - b.ca || a.uid - b.uid);
  const pick = Array.from({ length: 12 }, (_, i) => nfs[Math.floor((i * (nfs.length - 1)) / 11)]);
  const golden = pick.map((r) => ({ features: fx(r), estimate: Math.round(predict(model, r)) }));
  fs.writeFileSync(outGolden, JSON.stringify(golden, null, 1) + "\n");
  console.log(`wrote ${outGolden}`);
}
