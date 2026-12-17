import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { AVAILABLE_LOCALES, DEFAULT_LOCALE, LOCALES, RESOURCES, detectSystemLocale, isAvailableLocale, isLocale } from "./index";
import { PLAYER_GROUPS, STAFF_GROUPS, allKeys } from "../lib/groups";
import { TIPS } from "../lib/tips";
import { TRAIT_KEYS } from "../lib/traits";

/** Flattens a nested JSON object into dotted key -> leaf value pairs (arrays kept as leaf values). */
function flatten(obj: Record<string, unknown>, prefix = ""): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(obj)) {
    const path = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) {
      Object.assign(out, flatten(v as Record<string, unknown>, path));
    } else {
      out[path] = v;
    }
  }
  return out;
}

/** Extracts sorted `{{placeholder}}` names from a translation string. */
function placeholders(s: string): string[] {
  return [...s.matchAll(/\{\{\s*([a-zA-Z0-9_]+)\s*\}\}/g)].map((m) => m[1]).sort();
}

describe("i18n", () => {
  it("validates locale codes and system detection", () => {
    expect(LOCALES).toEqual(["en", "es", "pt", "fr", "de"]);
    expect(isLocale("en")).toBe(true);
    expect(isLocale("de")).toBe(true);
    expect(isLocale("xx")).toBe(false);
    expect(isAvailableLocale("en")).toBe(true);
    expect(detectSystemLocale("en-US")).toBe("en");
    expect(detectSystemLocale("xx-YY")).toBe(DEFAULT_LOCALE);
    expect(detectSystemLocale(null)).toBe(DEFAULT_LOCALE);
  });

  it("covers every tip id in en/common.json", () => {
    const tips = (RESOURCES.en.common as { tips: Record<string, string> }).tips;
    for (const tip of TIPS) {
      expect(tips[tip.id], `missing en/common.json tips.${tip.id}`).toBe(tip.text);
    }
  });

  it("covers every player/staff attribute and trait key in en/fm.json", () => {
    const fm = RESOURCES.en.fm as {
      attributes: Record<string, string>;
      traits: Record<string, string>;
      roles: Record<string, string>;
    };
    for (const key of allKeys(PLAYER_GROUPS)) {
      expect(fm.attributes[key], `missing en/fm.json attributes.${key}`).toBeTruthy();
    }
    for (const key of allKeys(STAFF_GROUPS)) {
      expect(fm.attributes[key], `missing en/fm.json attributes.${key}`).toBeTruthy();
    }
    for (const key of TRAIT_KEYS) {
      expect(fm.traits[key], `missing en/fm.json traits.${key}`).toBeTruthy();
    }
    const rolesFile = JSON.parse(readFileSync(resolve(__dirname, "../../../roles/fm27.json"), "utf8")) as {
      roles: { name: string }[];
    };
    for (const r of rolesFile.roles) {
      expect(fm.roles[r.name], `missing en/fm.json roles.${r.name}`).toBe(r.name);
    }
  });

  it("keeps 100% key and placeholder parity across all bundled locales", () => {
    const namespaces = ["common", "screens", "fm"] as const;
    for (const locale of AVAILABLE_LOCALES) {
      if (locale === "en") continue;
      const bundle = RESOURCES[locale as keyof typeof RESOURCES];
      expect(bundle, `missing resource bundle for ${locale}`).toBeDefined();
      for (const ns of namespaces) {
        const enFlat = flatten(RESOURCES.en[ns] as Record<string, unknown>);
        const locFlat = flatten(bundle[ns] as Record<string, unknown>);
        expect(Object.keys(locFlat).sort(), `${locale}/${ns}.json keys differ from en`).toEqual(
          Object.keys(enFlat).sort(),
        );
        for (const [k, enVal] of Object.entries(enFlat)) {
          const locVal = locFlat[k];
          if (typeof enVal === "string") {
            expect(typeof locVal, `${locale}/${ns}.json ${k} should be a string`).toBe("string");
            expect(placeholders(locVal as string), `${locale}/${ns}.json ${k} placeholders`).toEqual(
              placeholders(enVal),
            );
          } else if (Array.isArray(enVal)) {
            expect(Array.isArray(locVal), `${locale}/${ns}.json ${k} should be an array`).toBe(true);
            expect((locVal as unknown[]).length, `${locale}/${ns}.json ${k} length`).toBe(enVal.length);
          }
        }
      }
    }
  });
});
