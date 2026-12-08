import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { describe, expect, it } from "vitest";

const SRC = join(__dirname, "..", "src");
const TOKENS = join(SRC, "styles", "tokens.css");
const COLOUR = /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|oklch\(/i;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

/** Custom properties declared inside the first block that `selector` opens. */
function tokenNames(css: string, selector: RegExp): string[] {
  const start = css.search(selector);
  expect(start, `block ${selector}`).toBeGreaterThanOrEqual(0);
  const open = css.indexOf("{", start);
  let depth = 0;
  let end = open;
  for (; end < css.length; end++) {
    if (css[end] === "{") depth++;
    if (css[end] === "}" && --depth === 0) break;
  }
  return [...css.slice(open, end).matchAll(/--[\w-]+(?=\s*:)/g)].map((m) => m[0]).sort();
}

describe("colours", () => {
  it("come only from tokens.css", () => {
    const offenders = files(SRC)
      .filter((f) => /\.(css|astro)$/.test(f) && f !== TOKENS)
      .filter((f) => COLOUR.test(readFileSync(f, "utf8").replace(/&#\d+;|&#x[0-9a-f]+;/gi, "")))
      .map((f) => relative(SRC, f).split(sep).join("/"));
    expect(offenders).toEqual([]);
  });

  it("define the same tokens for dark and light", () => {
    const css = readFileSync(TOKENS, "utf8");
    const dark = tokenNames(css, /:root\s*\{/);
    const light = tokenNames(css, /@media \(prefers-color-scheme: light\)/);
    expect(dark.length).toBeGreaterThan(10);
    expect(light).toEqual(dark);
  });
});
