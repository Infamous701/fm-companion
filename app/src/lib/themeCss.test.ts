// Checks on styles.css itself: every theme is complete, text stays readable, and no colour is
// written outside the theme tokens. The colours are read from the file, so this cannot drift from what ships.

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { THEMES } from "./theme";

const raw = readFileSync(new URL("../styles.css", import.meta.url), "utf8");
const css = raw.replace(/\/\*[\s\S]*?\*\//g, "");

/** Token name -> value, for every `[data-theme="x"] { ... }` block. */
function palettes(): Record<string, Record<string, string>> {
  const out: Record<string, Record<string, string>> = {};
  for (const m of css.matchAll(/\[data-theme="(\w+)"\]\s*\{([^}]*)\}/g)) {
    const tokens: Record<string, string> = {};
    for (const t of m[2].matchAll(/--([\w-]+):\s*([^;]+);/g)) tokens[t[1]] = t[2].trim();
    out[m[1]] = tokens;
  }
  return out;
}

const hex = (h: string): number[] => {
  const v = h.replace("#", "");
  return [0, 2, 4].map((i) => parseInt(v.slice(i, i + 2), 16) / 255);
};
const luminance = (rgb: number[]): number => {
  const [r, g, b] = rgb.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** WCAG contrast ratio of two #rrggbb colours. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(hex(a)), luminance(hex(b))].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

const all = palettes();
const names = THEMES.filter((t) => t.id !== "system").map((t) => t.id);

describe("styles.css themes", () => {
  it("has a colour block for every listed theme", () => {
    for (const n of names) expect(all[n], `missing block for ${n}`).toBeDefined();
  });

  it("defines the same tokens in every theme", () => {
    const want = Object.keys(all.dark).sort();
    for (const n of names) expect(Object.keys(all[n]).sort(), n).toEqual(want);
  });

  // Body text and anything the user reads must reach WCAG AA (4.5:1).
  it.each(names)("%s: text, muted text, accent and status colours reach 4.5:1", (n) => {
    const t = all[n];
    const bad: string[] = [];
    const check = (label: string, fg: string, bg: string, min: number) => {
      const r = contrast(t[fg], t[bg]);
      if (r < min) bad.push(`${label} ${r.toFixed(2)} < ${min}`);
    };
    for (const bg of ["bg", "surface", "raised"]) {
      check(`text on ${bg}`, "text", bg, 4.5);
      check(`muted on ${bg}`, "muted", bg, 4.5);
    }
    check("accent on bg", "accent", "bg", 4.5);
    check("accent-ink on accent", "accent-ink", "accent", 4.5);
    for (const s of ["ok", "warn", "bad", "info"]) check(`${s} on bg`, s, "bg", 4.5);
    expect(bad, n).toEqual([]);
  });

  // Hints and the rating scale are secondary or large, so the lower 3:1 guideline for them.
  it.each(names)("%s: faint text and rating colours reach 3:1", (n) => {
    const t = all[n];
    const bad: string[] = [];
    // Placeholders sit in inputs, which use the sunken background.
    for (const bg of ["bg", "sunken", "surface"]) {
      const r0 = contrast(t.faint, t[bg]);
      if (r0 < 3) bad.push(`faint on ${bg} ${r0.toFixed(2)} < 3`);
    }
    for (const v of ["v1", "v2", "v3", "v4", "v5"]) {
      const r = contrast(t[v], t.surface);
      if (r < 3) bad.push(`${v} on surface ${r.toFixed(2)} < 3`);
    }
    expect(bad, n).toEqual([]);
  });
});

describe("styles.css colours", () => {
  it("writes no colour outside the theme and shared tokens", () => {
    // Take out the token blocks (they start at the left edge with :root or [data-theme), then look at what is left.
    const rest = css.replace(/^(?::root|\[data-theme)[^{]*\{[^}]*\}/gm, "");
    const found = [...rest.matchAll(/#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\)/g)].map((m) => m[0]);
    expect(found).toEqual([]);
  });
});
