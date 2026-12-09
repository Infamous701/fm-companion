// Copies each listed release's installer (the NSIS -setup.exe; an .msi in the release is ignored, as the app updates
// itself with the .exe) into public/download/, checks Cloudflare Pages' file size limit, keeps the
// installer's updater signature (its .sig file) when the release has one,
// writes SHA256SUMS-<version>.txt and src/data/downloads.generated.json (sizes and hashes for the pages).
// Usage: node scripts/prepare-downloads.mjs --from <folder with the release assets>
import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const PAGES_LIMIT = 25 * 1024 * 1024;

/** Our published name; must match installerName() in src/lib/releases.ts (tests/prepare.test.ts checks). */
/** @param {string} version */
const ourName = (version) => `fm-companion-${version}-setup.exe`;

/** Names the installer may have in the GitHub release: ours, or the one Tauri's bundler gives it. */
/** @param {string} version @param {string[]} files */
function candidates(version, files) {
  return files.filter((f) => f === ourName(version) || f.endsWith(`_${version}_x64-setup.exe`));
}

/**
 * @param {{ releases: import("../src/lib/releases").Release[]; sourceDir: string; outDir: string; generatedPath: string; maxBytes?: number }} options
 * @returns {Promise<import("../src/lib/releases").Downloads>}
 */
export async function prepareDownloads({ releases, sourceDir, outDir, generatedPath, maxBytes = PAGES_LIMIT }) {
  const files = releases.length ? await readdir(sourceDir) : [];
  /** @type {import("../src/lib/releases").Downloads} */
  const result = {};
  for (const { version } of releases) {
    const [found] = candidates(version, files);
    if (!found) throw new Error(`Release ${version}: installer not found (expected ${ourName(version)} or Tauri's name) in ${sourceDir}`);
    const name = ourName(version);
    const source = join(sourceDir, found);
    const { size } = await stat(source);
    if (size > maxBytes) {
      throw new Error(`${name} is ${(size / 1048576).toFixed(1)} MiB, over the 25 MiB Cloudflare Pages limit. Host it in R2 instead (see docs/superpowers/specs/2026-12-08-website-design.md).`);
    }
    const sha256 = createHash("sha256").update(await readFile(source)).digest("hex");
    await mkdir(outDir, { recursive: true });
    await copyFile(source, join(outDir, name));
    /** @type {import("../src/lib/releases").FileInfo} */
    const exe = { name, bytes: size, sha256 };
    // the updater's signature of the installer (`<file>.sig`, made by the release build), for /updates/latest.json
    if (files.includes(`${found}.sig`)) exe.signature = (await readFile(`${source}.sig`, "utf8")).trim();
    const sums = `SHA256SUMS-${version}.txt`;
    await writeFile(join(outDir, sums), `${sha256}  ${name}\n`);
    result[version] = { exe, sums };
  }
  await writeFile(generatedPath, JSON.stringify(result, null, 2) + "\n");
  return result;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const at = process.argv.indexOf("--from");
  if (at < 0 || !process.argv[at + 1]) {
    console.error("Usage: node scripts/prepare-downloads.mjs --from <folder>");
    process.exit(1);
  }
  const site = resolve(fileURLToPath(import.meta.url), "..", "..");
  try {
    const releases = JSON.parse(await readFile(join(site, "src", "data", "releases.json"), "utf8"));
    const result = await prepareDownloads({
      releases,
      sourceDir: resolve(process.argv[at + 1]),
      outDir: join(site, "public", "download"),
      generatedPath: join(site, "src", "data", "downloads.generated.json"),
    });
    console.log(`Prepared downloads for: ${Object.keys(result).join(", ") || "no releases"}`);
  } catch (err) {
    console.error(err instanceof Error ? err.message : err);
    process.exit(1);
  }
}
