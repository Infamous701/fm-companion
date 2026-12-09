// Copies each listed release's installers into public/download/, checks Cloudflare Pages' file size limit, keeps the
// installer's updater signature (its .sig file) when the release has one,
// writes SHA256SUMS-<version>.txt and src/data/downloads.generated.json (sizes and hashes for the pages).
// Usage: node scripts/prepare-downloads.mjs --from <folder with the release assets>
import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const PAGES_LIMIT = 25 * 1024 * 1024;

/** Our published names; must match installerName() in src/lib/releases.ts (tests/prepare.test.ts checks). */
/** @param {string} version @param {"exe" | "msi"} kind */
const ourName = (version, kind) =>
  kind === "exe" ? `fm-companion-${version}-setup.exe` : `fm-companion-${version}.msi`;

/** Names the file may have in the GitHub release: ours, or the ones Tauri's bundler gives it. */
/** @param {string} version @param {"exe" | "msi"} kind @param {string[]} files */
function candidates(version, kind, files) {
  const tauri = (/** @type {string} */ f) =>
    kind === "exe" ? f.endsWith(`_${version}_x64-setup.exe`) : f.includes(`_${version}_x64_`) && f.endsWith(".msi");
  return files.filter((f) => f === ourName(version, kind) || tauri(f));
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
    /** @type {import("../src/lib/releases").Downloads[string]} */
    const entry = {};
    const sums = [];
    for (const kind of /** @type {const} */ (["exe", "msi"])) {
      const [found] = candidates(version, kind, files);
      if (!found) {
        if (kind === "exe") throw new Error(`Release ${version}: installer not found (expected ${ourName(version, "exe")} or Tauri's name) in ${sourceDir}`);
        continue;
      }
      const name = ourName(version, kind);
      const source = join(sourceDir, found);
      const { size } = await stat(source);
      if (size > maxBytes) {
        throw new Error(`${name} is ${(size / 1048576).toFixed(1)} MiB, over the 25 MiB Cloudflare Pages limit. Host it in R2 instead (see docs/superpowers/specs/2026-12-08-website-design.md).`);
      }
      const sha256 = createHash("sha256").update(await readFile(source)).digest("hex");
      await mkdir(outDir, { recursive: true });
      await copyFile(source, join(outDir, name));
      entry[kind] = { name, bytes: size, sha256 };
      // the updater's signature of the installer (`<file>.sig`, made by the release build), for /updates/latest.json
      if (kind === "exe" && files.includes(`${found}.sig`)) {
        entry.exe = { ...entry.exe, signature: (await readFile(`${source}.sig`, "utf8")).trim() };
      }
      sums.push(`${sha256}  ${name}`);
    }
    entry.sums = `SHA256SUMS-${version}.txt`;
    await writeFile(join(outDir, entry.sums), sums.join("\n") + "\n");
    result[version] = entry;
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
