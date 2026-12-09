// Writes app/src-tauri/THIRD-PARTY-NOTICES.txt: the licences of everything built into the app, shown in
// Settings > Help & About > Open-source licences. Run it from the repo root after changing dependencies:
//   node scripts/third-party-notices.mjs
// Needs cargo-about (`cargo install cargo-about --locked --features cli`) and `npm ci` in app/.
// `--check` exits non-zero when the committed file is out of date, without writing it.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, "$1")), "..");
const out = path.join(root, "app/src-tauri/THIRD-PARTY-NOTICES.txt");
const rule = "=".repeat(80);
const thin = "-".repeat(80);

/** The licence texts of the Rust crates the app is built from (Windows target, no build or dev dependencies). */
function rust() {
  const tmp = path.join(root, "target", "rust-notices.txt");
  fs.mkdirSync(path.dirname(tmp), { recursive: true });
  execFileSync(
    "cargo",
    ["about", "generate", "--locked", "--fail", "-c", "licenses/about.toml", "-m", "app/src-tauri/Cargo.toml",
      "licenses/about.hbs", "-o", tmp],
    { cwd: root, stdio: ["ignore", "ignore", "inherit"] },
  );
  const text = fs.readFileSync(tmp, "utf8");
  fs.rmSync(tmp);
  return text.replace(/\r\n/g, "\n").trim();
}

/** The npm packages bundled into the window (the app's production dependencies), each with its licence file. */
function npm() {
  const lock = JSON.parse(fs.readFileSync(path.join(root, "app/package-lock.json"), "utf8"));
  const parts = [];
  for (const [key, pkg] of Object.entries(lock.packages).sort(([a], [b]) => a.localeCompare(b))) {
    if (!key.startsWith("node_modules/") || pkg.dev || pkg.optional) continue;
    const name = key.slice(key.lastIndexOf("node_modules/") + "node_modules/".length);
    const dir = path.join(root, "app", key);
    // LICENSE, LICENSE.md, or for a dual licence LICENSE-MIT / LICENSE-APACHE-2.0 (MIT is used then).
    const files = fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => /^(licen[cs]e|copying)([-._].*)?$/i.test(f)) : [];
    const file = files.find((f) => /mit/i.test(f)) ?? files[0];
    if (!file) throw new Error(`${name}: no licence file in ${dir} (run npm ci in app/)`);
    const text = fs.readFileSync(path.join(dir, file), "utf8").replace(/\r\n/g, "\n").trim();
    parts.push(`${rule}\n${name} ${pkg.version} (${pkg.license})\n${thin}\n${text}`);
  }
  return parts.join("\n\n");
}

const fmSuperScout = fs.readFileSync(path.join(root, "licenses/FMSuperScout-LICENSE.txt"), "utf8").trim();

const text = `FM Companion: third-party notices

FM Companion is MIT licensed (https://github.com/Infamous701/fm-companion). It is built with the open-source
software below, whose licences ask that these notices go with every copy. Every package and crate is used
unmodified; their source is on npmjs.com and crates.io (for the MPL-2.0 crates too).

The game memory offsets in its layouts come from FMSuperScout (https://github.com/mavarobli/FMSuperScout,
core/Fields.cs), whose offsets credit tdg6661's Cheat Engine tables. The base list of each role's key and
preferable attributes comes from edgardavids8, "FM26: Important Attributes for Every Role", on sortitoutsi.net.
FM Companion is a fan-made tool, not affiliated with Sports Interactive or SEGA. Football Manager is a trademark
of Sports Interactive.

${rule}
FMSuperScout (MIT)
${thin}
${fmSuperScout}


PACKAGES IN THE WINDOW (npm)

${npm()}


RUST CRATES

${rust()}
`;

if (process.argv.includes("--check")) {
  const now = fs.existsSync(out) ? fs.readFileSync(out, "utf8").replace(/\r\n/g, "\n") : "";
  if (now !== text) {
    console.error("THIRD-PARTY-NOTICES.txt is out of date: run node scripts/third-party-notices.mjs");
    process.exit(1);
  }
  console.log("THIRD-PARTY-NOTICES.txt is up to date");
} else {
  fs.writeFileSync(out, text);
  console.log(`wrote ${path.relative(root, out)} (${Math.round(text.length / 1024)} KB)`);
}
