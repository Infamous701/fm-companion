import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { describe, expect, it } from "vitest";

const SRC = join(__dirname, "..", "src");
const TOKENS = join(SRC, "styles", "tokens.css");
const COLOUR = /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|oklch\(/i;

const BOARD_TOKENS = [
  "--board", "--board-deep", "--chalk", "--chalk-muted", "--chalk-yellow", "--chalk-red",
  "--wood", "--note-yellow", "--note-blue", "--note-pink", "--ink",
];

/** Text colour on background, each pair at least WCAG AA (4.5:1). */
const TEXT_PAIRS: [string, string][] = [
  ...["--chalk", "--chalk-muted", "--chalk-yellow", "--chalk-red"].flatMap(
    (fg) => ["--board", "--board-deep"].map((bg) => [fg, bg] as [string, string]),
  ),
  ["--ink", "--note-yellow"],
  ["--ink", "--note-blue"],
  ["--ink", "--note-pink"],
  ["--board-deep", "--chalk"],
];

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

/** Six-digit hex value of every `--name: #rrggbb` declaration in tokens.css. */
function hexTokens(css: string): Map<string, string> {
  return new Map([...css.matchAll(/(--[\w-]+)\s*:\s*(#[0-9a-f]{6})\b/gi)].map((m) => [m[1], m[2]]));
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

describe("colours", () => {
  it("come only from tokens.css", () => {
    const offenders = files(SRC)
      .filter((f) => /\.(css|astro)$/.test(f) && f !== TOKENS)
      .filter((f) => COLOUR.test(readFileSync(f, "utf8").replace(/&#\d+;|&#x[0-9a-f]+;/gi, "")))
      .map((f) => relative(SRC, f).split(sep).join("/"));
    expect(offenders).toEqual([]);
  });

  it("defines every board token", () => {
    const tokens = hexTokens(readFileSync(TOKENS, "utf8"));
    expect(BOARD_TOKENS.filter((t) => !tokens.has(t))).toEqual([]);
  });

  it("has no light mode", () => {
    const offenders = files(SRC)
      .filter((f) => /prefers-color-scheme/.test(readFileSync(f, "utf8")))
      .map((f) => relative(SRC, f).split(sep).join("/"));
    expect(offenders).toEqual([]);
  });

  it("text pairs meet WCAG AA", () => {
    const tokens = hexTokens(readFileSync(TOKENS, "utf8"));
    const failing = TEXT_PAIRS.map(([fg, bg]) => ({ fg, bg, ratio: contrast(tokens.get(fg) ?? "#000000", tokens.get(bg) ?? "#000000") }))
      .filter((p) => p.ratio < 4.5)
      .map((p) => `${p.fg} on ${p.bg}: ${p.ratio.toFixed(2)}`);
    expect(failing).toEqual([]);
  });
});

describe("tactics board details", () => {
  const css = readFileSync(join(SRC, "styles", "site.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

  it("tilts things only on the home page (inner pages stay calm)", () => {
    // A sticky note tilts by its own --tilt (0 unless a page asks), hand-writing and tape always lean a little.
    const allowed = /^(\.home\b|\.hero\b|\.closing\b|\.hand\b|\.tape\b|\.sticky\b)/;
    const offenders = [...css.matchAll(/([^{}]+)\{[^{}]*rotate\(/g)]
      .flatMap((m) => m[1].split(",").map((s) => s.trim()))
      .filter((sel) => !allowed.test(sel));
    expect(offenders).toEqual([]);
  });

  it("keeps the focus ring visible on sticky notes", () => {
    expect(css).toMatch(/\.sticky :focus-visible\s*\{[^}]*outline-color:\s*var\(--ink\)/);
  });
});
