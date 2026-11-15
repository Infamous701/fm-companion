// Replaces the out-of-possession roles in roles/fm27.json with the ones read from FM27 profile screenshots
// (oop-highlights.txt, from read-highlights.ps1). Usage: node apply-oop.js   (rewrites roles/fm27.json)
const fs = require('fs');
const path = require('path');
const file = path.join(__dirname, '..', '..', 'roles', 'fm27.json');
const d = JSON.parse(fs.readFileSync(file, 'utf8'));
const text = fs.readFileSync(path.join(__dirname, 'oop-highlights.txt'), 'utf8').replace(/^﻿/, '');

// Parse "== OOP\<Role> - OOP.png" blocks with "  oop key: a, b" and "  oop preferable: c" lines.
const read = {};
let cur = null;
for (const line of text.split(/\r?\n/)) {
  let m = line.match(/^== OOP\\(.+) - OOP\.png$/);
  if (m) { cur = read[m[1]] = { key: [], preferable: [] }; continue; }
  m = line.match(/^\s+oop (key|preferable): (.*)$/);
  if (m && cur) cur[m[1]] = m[2].split(',').map(s => s.trim()).filter(Boolean);
  else if (line.trim() && cur) throw new Error(`unexpected line for ${Object.keys(read).pop()}: ${line}`);
}

// The role lists the game shows per position (as seen on the profile, 2026-11-14), in the game's order.
// Mirrored positions (DL/DR, WBL/WBR, ML/MR, AML/AMR) were read on one side only.
const LISTS = [
  { positions: ['GK'], seen: 'GK (Alisson)', roles: ['Goalkeeper', 'Sweeper Keeper', 'Line-Holding Goalkeeper'] },
  { positions: ['DC'], seen: 'DC (Virgil van Dijk)', roles: ['Centre-Back', 'Wide Centre-Back', 'Stopping Centre-Back', 'Stopping Wide Centre-Back', 'Covering Centre-Back', 'Covering Wide Centre-Back'] },
  { positions: ['DL', 'DR'], seen: 'DR (Ronald Araujo)', roles: ['Pressing Full-Back', 'Full-Back', 'Holding Full-Back'] },
  { positions: ['WBL', 'WBR'], seen: 'WBR (Conor Bradley)', roles: ['Pressing Wing-Back', 'Wing-Back', 'Holding Wing-Back'] },
  { positions: ['DM'], seen: 'DM (Wataru Endo)', roles: ['Defensive Midfielder', 'Screening Defensive Midfielder', 'Pressing Defensive Midfielder', 'Wide Covering Defensive Midfielder', 'Dropping Defensive Midfielder'] },
  { positions: ['MC'], seen: 'MC (Alexis Mac Allister)', roles: ['Central Midfielder', 'Pressing Central Midfielder', 'Wide Covering Central Midfielder', 'Screening Central Midfielder'] },
  { positions: ['ML', 'MR'], seen: 'MR (Jeremie Frimpong)', roles: ['Wide Midfielder', 'Tracking Wide Midfielder', 'Wide Outlet Wide Midfielder'] },
  { positions: ['AMC'], seen: 'AMC (Florian Wirtz)', roles: ['Attacking Midfielder', 'Tracking Attacking Midfielder', 'Splitting Outlet Attacking Midfielder', 'Central Outlet Attacking Midfielder'] },
  { positions: ['AML', 'AMR'], seen: 'AML (Florian Wirtz)', roles: ['Winger', 'Tracking Winger', 'Inside Outlet Winger', 'Wide Outlet Winger'] },
  { positions: ['ST'], seen: 'ST (Florian Wirtz)', roles: ['Tracking Centre Forward', 'Centre Forward', 'Splitting Outlet Centre Forward', 'Central Outlet Centre Forward'] },
];

const oop = [];
for (const L of LISTS) {
  const one = L.positions.length === 1;
  for (const name of L.roles) {
    const r = read[name];
    if (!r) throw new Error(`no reading for ${name}`);
    if (!r.key.length) throw new Error(`${name}: no key attributes read`);
    const overlap = r.key.filter(k => r.preferable.includes(k));
    if (overlap.length) throw new Error(`${name}: both key and preferable: ${overlap}`);
    oop.push({
      name, phase: 'oop', positions: L.positions, key: r.key, preferable: r.preferable, status: 'confirmed',
      source: `FM27 profile screenshot, 2026-11-14, Liverpool save; role list read at ${L.seen}` +
        (one ? '' : `; ${L.positions.join('/')} list the same roles (checked in the role orders, 2026-11-14)`),
    });
  }
}
const used = new Set(LISTS.flatMap(l => l.roles));
for (const n of Object.keys(read)) if (!used.has(n)) throw new Error(`reading not placed: ${n}`);

const before = d.roles.filter(r => r.phase === 'oop').length;
d.roles = d.roles.filter(r => r.phase !== 'oop').concat(oop);
fs.writeFileSync(file, JSON.stringify(d, null, 2).replace(/\[\n\s+("[^"\n]*",?\n\s+)*"[^"\n]*"\n\s+\]/g, m => '[' + m.slice(1, -1).split(',').map(x => x.trim()).join(', ') + ']') + '\n');
console.log(`out of possession: ${before} roles replaced by ${oop.length}`);
