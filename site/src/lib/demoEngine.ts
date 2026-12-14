/** Pure, unit-tested filter, search, sort and projection helpers for the browser Interactive Demo. */

import { DEMO_GAME_DATE, type DemoAttributes, type DemoPlayer, type PosGroup } from "../data/demoPlayers";

export type DemoMode = "now" | "forecast" | "pa";
export type DemoQuick = "wonderkids" | "highgrowth" | "free" | "expiring" | "elite";
export type DemoSortKey = "name" | "age" | "ca" | "forecastCa" | "pa" | "roleScore" | "valueM" | "wageK";

export interface DemoQuery {
  text: string;
  group: PosGroup | "all";
  quicks: DemoQuick[];
  sortBy: DemoSortKey;
  sortDesc: boolean;
  mode: DemoMode;
}

export interface ParsedSearch {
  caMin?: number;
  caMax?: number;
  paMin?: number;
  paMax?: number;
  ageMin?: number;
  ageMax?: number;
  pos?: string;
  free?: boolean;
  wonderkids?: boolean;
  expiring?: boolean;
  highgrowth?: boolean;
  freeText: string[];
}

function parseRange(token: string): { min?: number; max?: number } | null {
  const m = /^(\d+)?-(\d+)?$/.exec(token);
  if (m) {
    const min = m[1] ? Number(m[1]) : undefined;
    const max = m[2] ? Number(m[2]) : undefined;
    if (min === undefined && max === undefined) return null;
    return { min, max };
  }
  if (/^\d+$/.test(token)) {
    const n = Number(token);
    return { min: n, max: n };
  }
  return null;
}

/** Parses FM Companion-style search text like `pa 165- age -21 pos st` alongside plain name search. */
export function parseDemoSearch(raw: string): ParsedSearch {
  const tokens = raw.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const out: ParsedSearch = { freeText: [] };
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const next = tokens[i + 1];
    if (t === "free" || t === "freeagent") {
      out.free = true;
      continue;
    }
    if (t === "wonderkids" || t === "wonderkid") {
      out.wonderkids = true;
      continue;
    }
    if (t === "expiring") {
      out.expiring = true;
      continue;
    }
    if (t === "highgrowth") {
      out.highgrowth = true;
      continue;
    }
    if ((t === "pa" || t === "ca" || t === "age") && next) {
      const r = parseRange(next);
      if (r) {
        if (t === "pa") {
          if (r.min !== undefined) out.paMin = r.min;
          if (r.max !== undefined) out.paMax = r.max;
        } else if (t === "ca") {
          if (r.min !== undefined) out.caMin = r.min;
          if (r.max !== undefined) out.caMax = r.max;
        } else {
          if (r.min !== undefined) out.ageMin = r.min;
          if (r.max !== undefined) out.ageMax = r.max;
        }
        i++;
        continue;
      }
    }
    if (t === "pos" && next) {
      out.pos = next.toUpperCase();
      i++;
      continue;
    }
    out.freeText.push(t);
  }
  return out;
}

export function isExpiringWithin12m(expires: string | null, gameDate = DEMO_GAME_DATE): boolean {
  if (!expires) return false;
  const exp = Date.parse(`${expires}T00:00:00Z`);
  const now = Date.parse(`${gameDate}T00:00:00Z`);
  if (Number.isNaN(exp) || Number.isNaN(now)) return false;
  return exp - now <= 366 * 86_400_000;
}

export function roleScoreFor(p: DemoPlayer, mode: DemoMode): number {
  return mode === "pa" ? p.roleScorePa : mode === "forecast" ? p.roleScoreForecast : p.roleScoreNow;
}

export function abilityFor(p: DemoPlayer, mode: DemoMode): number {
  return mode === "pa" ? p.pa : mode === "forecast" ? p.forecastCa : p.ca;
}

/** Projects a player's attributes cleanly for Forecast or PA mode based on their CA delta. */
export function projectedAttrs(p: DemoPlayer, mode: DemoMode): DemoAttributes {
  if (mode === "now") return { ...p.attrs };
  const targetCa = abilityFor(p, mode);
  const delta = targetCa - p.ca;
  const shift = delta / 16; // ~+1 attribute per 16 CA points
  const clamp = (v: number, bonus: number) => Math.max(1, Math.min(20, Math.round(v + bonus)));
  const out = {} as DemoAttributes;
  for (const [k, v] of Object.entries(p.attrs) as [keyof DemoAttributes, number][]) {
    // Only boost attributes meaningfully used by the player (v >= 9)
    const weight = v >= 12 ? 1.15 : v >= 9 ? 0.75 : 0.25;
    out[k] = clamp(v, shift * weight);
  }
  return out;
}

export function filterAndSortDemo(players: readonly DemoPlayer[], q: DemoQuery): DemoPlayer[] {
  const parsed = parseDemoSearch(q.text);
  const quicks = new Set(q.quicks);

  const filtered = players.filter((p) => {
    if (q.group !== "all" && p.group !== q.group) return false;

    if (parsed.free || quicks.has("free")) {
      if (p.club !== null) return false;
    }
    if (parsed.wonderkids || quicks.has("wonderkids")) {
      if (!(p.age <= 21 && p.pa >= 170)) return false;
    }
    if (parsed.highgrowth || quicks.has("highgrowth")) {
      if (p.forecastCa - p.ca < 20) return false;
    }
    if (parsed.expiring || quicks.has("expiring")) {
      if (!isExpiringWithin12m(p.contractExpires)) return false;
    }
    if (quicks.has("elite")) {
      if (p.ca < 160) return false;
    }

    if (parsed.caMin !== undefined && p.ca < parsed.caMin) return false;
    if (parsed.caMax !== undefined && p.ca > parsed.caMax) return false;
    if (parsed.paMin !== undefined && p.pa < parsed.paMin) return false;
    if (parsed.paMax !== undefined && p.pa > parsed.paMax) return false;
    if (parsed.ageMin !== undefined && p.age < parsed.ageMin) return false;
    if (parsed.ageMax !== undefined && p.age > parsed.ageMax) return false;
    if (parsed.pos && !p.positions.some((pos) => pos.toUpperCase() === parsed.pos)) return false;

    if (parsed.freeText.length > 0) {
      const hay = `${p.name} ${p.club ?? "free agent"} ${p.nation} ${p.nationCode} ${p.bestRole} ${p.positions.join(" ")}`.toLowerCase();
      if (!parsed.freeText.every((term) => hay.includes(term))) return false;
    }
    return true;
  });

  const dir = q.sortDesc ? -1 : 1;
  return [...filtered].sort((a, b) => {
    let cmp = 0;
    switch (q.sortBy) {
      case "name":
        cmp = a.name.localeCompare(b.name);
        break;
      case "age":
        cmp = a.age - b.age;
        break;
      case "ca":
        cmp = a.ca - b.ca;
        break;
      case "forecastCa":
        cmp = a.forecastCa - b.forecastCa;
        break;
      case "pa":
        cmp = a.pa - b.pa;
        break;
      case "roleScore":
        cmp = roleScoreFor(a, q.mode) - roleScoreFor(b, q.mode);
        break;
      case "valueM":
        cmp = (a.valueM ?? -1) - (b.valueM ?? -1);
        break;
      case "wageK":
        cmp = (a.wageK ?? -1) - (b.wageK ?? -1);
        break;
    }
    if (cmp !== 0) return cmp * dir;
    return b.pa - a.pa;
  });
}

export function abilityBand(n: number): "high" | "mid" | "low" {
  return n >= 155 ? "high" : n >= 135 ? "mid" : "low";
}

export function attrBand(n: number): "high" | "mid" | "low" {
  return n >= 16 ? "high" : n >= 12 ? "mid" : "low";
}

export function formatMoneyM(v: number | null): string {
  if (v === null) return "Free";
  return `€${v % 1 === 0 ? v.toFixed(0) : v.toFixed(1)}M`;
}

export function formatWageK(v: number | null): string {
  if (v === null) return "Free";
  return `€${v}K`;
}
