import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { feedbackUrl } from "../src/lib/links";

export const DIST = join(__dirname, "..", "dist");
const built = existsSync(join(DIST, "index.html"));

/** Every built HTML page, relative to dist/. */
export function pages(dir = DIST, base = ""): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    const rel = base ? `${base}/${name}` : name;
    if (statSync(path).isDirectory()) return name === "_astro" ? [] : pages(path, rel);
    return name.endsWith(".html") ? [rel] : [];
  });
}

export function html(page: string): string {
  return readFileSync(join(DIST, page), "utf8");
}

describe.skipIf(!built)("built site (run `npm run build` first)", () => {
  it.each(["index.html", "404.html"])("%s carries the shared footer and head", (page) => {
    const text = html(page);
    for (const needle of [
      "FMSuperScout",
      "tdg6661",
      "edgardavids8",
      "not affiliated with Sports Interactive or SEGA",
      feedbackUrl("bug").replace(/&/g, "&amp;"),
      '<meta name="viewport"',
    ]) {
      expect(text, needle).toContain(needle);
    }
  });

  it("loads no third-party scripts", () => {
    for (const page of pages()) expect(html(page), page).not.toMatch(/<script[^>]+src="https?:/);
  });
});

it("dist tests are not silently skipped in CI", () => {
  if (process.env.CI) expect(built, "dist/ missing: run npm run build before npm test").toBe(true);
});

describe.skipIf(!built)("downloads before the first release", () => {
  it.each(["index.html", "download/index.html"])("%s says Coming soon and links no installer", (page) => {
    const text = html(page);
    expect(text).toContain("Coming soon");
    expect(text).not.toContain('href="/download/');
  });
});
