// node filemap.mjs <comp.csv> <stats file>: pair archived 2029/30 league records in memory with the file's 2029 league
// lines (same team and goals/assists/PoM/yellows/fouls), then find, for every memory field, the file offset that agrees.
import fs from "node:fs";
const [csv, file] = process.argv.slice(2);
const byAddr = new Map();
for (const l of fs.readFileSync(csv, "utf8").split("\n").slice(1)) {
  const [a, k, , h] = l.split(",");
  if (!h) continue;
  const b = Buffer.from(h, "hex");
  (byAddr.get(a) ?? byAddr.set(a, { k, recs: [] }).get(a)).recs.push(b);
}
const perKey = new Map();
for (const [a, e] of byAddr) (perKey.get(e.k) ?? perKey.set(e.k, []).get(e.k)).push(e);
const archived = [];
for (const [, v] of perKey) {
  if (v.length !== 2) continue;
  const old = v.find((e) => Math.max(...e.recs.map((b) => b[0xa])) >= 20);
  if (old) archived.push(...old.recs);
}
const sig = (t, g, a, p, y, f, fa) => [t, g, a, p, y, f, fa].join(":");
const mem = new Map();
for (const b of archived) {
  if (b[0xa] === 0) continue;
  const s = sig(b.readUInt32LE(4), b[0xc], b[0x9a], b[0xa1], b[0x9f], b.readUInt16LE(0x46), b.readUInt16LE(0x48));
  mem.set(s, mem.has(s) ? null : b);
}
const F = fs.readFileSync(file);
const fileHits = new Map();
for (let o = 168; o + 168 <= F.length; o += 168) {
  const r = F.subarray(o, o + 168);
  if (r.readUInt16LE(0x13) !== 2029 || r[0x27] !== 1) continue;
  const s = sig(r.readUInt32LE(9), r[0x23], r[0x24], r[0x25], r[0x1d], r.readUInt16LE(0x3e), r.readUInt16LE(0x40));
  if (!mem.get(s)) continue;
  fileHits.set(s, fileHits.has(s) ? null : r);
}
const pairs = [];
for (const [s, r] of fileHits) if (r && mem.get(s)) pairs.push([mem.get(s), r]);
console.log("archived records", archived.length, "pairs", pairs.length);
const out = [];
for (let mo = 0x0d; mo < 0xac; mo++) {
  for (const w of [1, 2]) {
    if (mo + w > 0xac) continue;
    const mv = (b) => (w === 1 ? b[mo] : b.readUInt16LE(mo));
    const nz = pairs.filter(([m]) => mv(m) !== 0);
    if (nz.length < 30) continue;
    let best = null;
    for (let fo = 0; fo + w <= 168; fo++) {
      const fv = (r) => (w === 1 ? r[fo] : r.readUInt16LE(fo));
      const ok = nz.filter(([m, r]) => mv(m) === fv(r)).length / nz.length;
      if (!best || ok > best.ok) best = { fo, ok };
    }
    if (best.ok >= 0.6) out.push(`mem 0x${mo.toString(16)} u${w * 8} (nonzero ${nz.length}) -> file 0x${best.fo.toString(16)} ${(best.ok * 100).toFixed(1)}%`);
  }
}
console.log(out.join("\n"));
