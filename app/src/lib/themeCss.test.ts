// Checks on styles.css itself: every theme is complete, text stays readable, and no colour is
// written outside the theme tokens. The colours are read from the file, so this cannot drift from what ships.

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DARK_THEMES, LIGHT_THEMES, THEMES } from "./theme";

const entryUrl = new URL("../styles.css", import.meta.url);
/** Reads styles.css and inlines every local `@import "./..."` module so all stylesheets are checked together. */
function readBundleCss(url: URL): string {
  const text = readFileSync(url, "utf8");
  return text.replace(/@import\s+["'](\.[^"']+)["']\s*;/g, (_, rel: string) => readBundleCss(new URL(rel, url)));
}
const raw = readBundleCss(entryUrl);
const css = raw.replace(/\/\*[\s\S]*?\*\//g, "");

const tokensOf = (block: string): Record<string, string> => {
  const tokens: Record<string, string> = {};
  for (const t of block.matchAll(/--([\w-]+):\s*([^;]+);/g)) tokens[t[1]] = t[2].trim();
  return tokens;
};

/** Token name -> value, merged across every rule block targeting `[data-theme="x"]` (including grouped selectors). */
function themeBlocks(): Record<string, Record<string, string>> {
  const out: Record<string, Record<string, string>> = {};
  for (const m of css.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
    const selector = m[1];
    const tokens = tokensOf(m[2]);
    for (const dm of selector.matchAll(/\[data-theme="(\w+)"\]/g)) {
      const name = dm[1];
      out[name] = { ...(out[name] ?? {}), ...tokens };
    }
  }
  return out;
}

/** The tokens every theme shares: the `:root { ... }` block on its own (not the `:root, [data-theme="dark"]` one). */
const shared: Record<string, string> = tokensOf(/(?:^|\n):root\s*\{([^}]*)\}/.exec(css)?.[1] ?? "");

/** What each theme ends up with: the shared tokens, then its own. */
function palettes(): Record<string, Record<string, string>> {
  const out: Record<string, Record<string, string>> = {};
  for (const [name, own] of Object.entries(themeBlocks())) out[name] = { ...shared, ...own };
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
    for (const v of ["v1", "v2", "v3", "v4", "v5"]) {
      for (const bg of ["surface", "sunken"]) {
        const r = contrast(t[v], t[bg]);
        if (r < 4.5) bad.push(`${v} on ${bg} ${r.toFixed(2)} < 4.5`);
      }
    }
    expect(bad, n).toEqual([]);
  });

  // Faint hints are secondary/placeholder text, so the 3:1 guideline applies.
  it.each(names)("%s: faint text reaches 3:1", (n) => {
    const t = all[n];
    const bad: string[] = [];
    // Placeholders sit in inputs, which use the sunken background.
    for (const bg of ["bg", "sunken", "surface"]) {
      const r0 = contrast(t.faint, t[bg]);
      if (r0 < 3) bad.push(`faint on ${bg} ${r0.toFixed(2)} < 3`);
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

/** A colour in OKLab, the space where a distance matches how different two colours look. */
function oklab(h: string): number[] {
  const [r, g, b] = hex(h).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
/** How different two colours look, about 0 to 100 (around 2 is the least anyone can see). */
export const difference = (a: string, b: string): number => {
  const [x, y] = [oklab(a), oklab(b)];
  return Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]) * 100;
};

/**
 * The step from 15-17 to 18-20. The scale is one set of mid-tones for every theme, and its top two colours (an
 * olive-lime and a green) are close: 6.5. A 20 is told apart by its tinted pill as well; this floor stops the two
 * colours drifting any closer.
 */
const MIN_TOP_STEP = 6;
/** Every other step of the rating scale: no closer than it is today, so a change cannot make one worse. */
const MIN_STEP = 7.5;

describe("styles.css rating scale", () => {
  it.each(names)("%s: each band of the rating scale looks different from the next", (n) => {
    const t = all[n];
    const bad: string[] = [];
    for (let i = 1; i < 5; i++) {
      const d = difference(t[`v${i}`], t[`v${i + 1}`]);
      const min = i === 4 ? MIN_TOP_STEP : MIN_STEP;
      if (d < min) bad.push(`v${i} to v${i + 1}: ${d.toFixed(1)} < ${min}`);
    }
    expect(bad, n).toEqual([]);
  });

  it("measures a difference the way it looks", () => {
    expect(difference("#000000", "#000000")).toBe(0);
    expect(difference("#000000", "#ffffff")).toBeCloseTo(100, 0);
    // the old top two colours of the dark theme: the pair that could not be told apart
    expect(difference("#8dcb3f", "#4cd48b")).toBeCloseTo(7.8, 0);
  });

  it("uses one shared dark scale (monotonic luminance) and one shared light scale", () => {
    const bands = ["v1", "v2", "v3", "v4", "v5"] as const;
    const darkIds = DARK_THEMES.map((t) => t.id);
    const lightIds = LIGHT_THEMES.map((t) => t.id);
    for (const v of bands) {
      expect(shared[v], `shared ${v} should not be defined in :root`).toBeUndefined();
      const darkColor = all[darkIds[0]][v];
      const lightColor = all[lightIds[0]][v];
      expect(darkColor).toMatch(/^#[0-9a-f]{6}$/i);
      expect(lightColor).toMatch(/^#[0-9a-f]{6}$/i);
      for (const id of darkIds) expect(all[id][v], `${id} ${v}`).toBe(darkColor);
      for (const id of lightIds) expect(all[id][v], `${id} ${v}`).toBe(lightColor);
    }
    // Dark theme rating luminance rises monotonically from v1 (1-5) to v5 (18-20).
    const darkLums = bands.map((v) => luminance(hex(all[darkIds[0]][v])));
    for (let i = 0; i < darkLums.length - 1; i++) {
      expect(darkLums[i + 1], `dark v${i + 2} > v${i + 1}`).toBeGreaterThan(darkLums[i]);
    }
  });
});
