/**
 * Private download counts for the site's Pages Functions (functions/download, functions/updates).
 *
 * Counts, per day: installer downloads from the website, installers the app's updater fetched, and the app's update
 * checks (one at every start of a release build, so roughly "app starts"). Nothing about the visitor is kept: no IP
 * address, no user agent, no cookie; only the day, the kind, the version and the country Cloudflare names.
 * Rows are totals (`hit.n`), not a log of requests. Nothing is shown on the site; see docs/site-analytics.md.
 */

/** What a counted request was. */
export type HitKind = "download" | "update-download" | "update-check";

export type Hit = { kind: HitKind; version: string };

/** The app's updater (tauri-plugin-updater) names itself in the User-Agent, for the check and the download. */
const UPDATER = /^tauri-plugin-updater\//;
const BOTS = /bot|crawl|spider|slurp|preview|monitor|curl|wget|python|go-http|headless/i;
const INSTALLER = /^\/download\/fm-companion-(.+)-setup\.exe$/;

/**
 * Whether a GET should be counted, and as what; null when not. Only a request for the whole file, or the first part
 * of it, counts as a download (a download manager or a resumed download asks for the rest in more requests).
 */
export function classify(path: string, userAgent: string | null, range: string | null): Hit | null {
  const ua = userAgent ?? "";
  const updater = UPDATER.test(ua);
  if (path === "/updates/latest.json") return updater ? { kind: "update-check", version: "" } : null;
  const m = INSTALLER.exec(path);
  if (!m) return null;
  if (range && !/^bytes=0-/.test(range.trim())) return null;
  if (updater) return { kind: "update-download", version: m[1] };
  if (!ua || BOTS.test(ua)) return null;
  return { kind: "download", version: m[1] };
}

/** The slice of Cloudflare's D1 binding used here. */
export type CountDb = {
  prepare(sql: string): { bind(...values: unknown[]): { run(): Promise<unknown> } };
};

export const CREATE_SQL =
  "CREATE TABLE IF NOT EXISTS hit (day TEXT NOT NULL, kind TEXT NOT NULL, version TEXT NOT NULL, " +
  "country TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY (day, kind, version, country))";

export const UPSERT_SQL =
  "INSERT INTO hit (day, kind, version, country, n) VALUES (?1, ?2, ?3, ?4, 1) " +
  "ON CONFLICT (day, kind, version, country) DO UPDATE SET n = n + 1";

/** Adds one to today's total for this hit (UTC day). Makes the table the first time. */
export async function record(db: CountDb, hit: Hit, country: string | undefined, now = new Date()): Promise<void> {
  const day = now.toISOString().slice(0, 10);
  const args = [day, hit.kind, hit.version, country ?? ""];
  try {
    await db.prepare(UPSERT_SQL).bind(...args).run();
  } catch {
    await db.prepare(CREATE_SQL).bind().run();
    await db.prepare(UPSERT_SQL).bind(...args).run();
  }
}

/** The slice of a Pages Function's context used here. */
export type CountContext = {
  request: Request & { cf?: { country?: string } };
  env: { DB?: CountDb };
  next(): Promise<Response>;
  waitUntil(p: Promise<unknown>): void;
};

/**
 * Serves the file as usual and counts it afterwards, without holding the response up. Without a `DB` binding, or if
 * counting fails, the file is served all the same.
 */
export async function countAndServe(ctx: CountContext): Promise<Response> {
  const res = await ctx.next();
  const db = ctx.env.DB;
  if (!db || !res.ok) return res;
  const { request } = ctx;
  const hit = classify(new URL(request.url).pathname, request.headers.get("user-agent"), request.headers.get("range"));
  if (hit) ctx.waitUntil(record(db, hit, request.cf?.country).catch(() => undefined));
  return res;
}
