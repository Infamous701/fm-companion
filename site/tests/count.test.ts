import { describe, expect, it } from "vitest";
import { classify, countAndServe, CREATE_SQL, record, UPSERT_SQL, type CountContext, type CountDb } from "../src/lib/count";

const EXE = "/download/fm-companion-0.9.0-beta.2-setup.exe";
const CHROME = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36";
const UPDATER = "tauri-plugin-updater/2.14.1";

describe("classify", () => {
  it("counts a browser download of an installer with its version", () => {
    expect(classify(EXE, CHROME, null)).toEqual({ kind: "download", version: "0.9.0-beta.2" });
  });
  it("tells the app's updater apart, for the download and the check", () => {
    expect(classify(EXE, UPDATER, null)).toEqual({ kind: "update-download", version: "0.9.0-beta.2" });
    expect(classify("/updates/latest.json", UPDATER, null)).toEqual({ kind: "update-check", version: "" });
  });
  it("counts the first part of a ranged download, not the rest", () => {
    expect(classify(EXE, CHROME, "bytes=0-")).not.toBeNull();
    expect(classify(EXE, CHROME, "bytes=1048576-")).toBeNull();
  });
  it("leaves out bots, scripts, other files and someone opening latest.json", () => {
    expect(classify(EXE, "Googlebot/2.1", null)).toBeNull();
    expect(classify(EXE, "curl/8.4.0", null)).toBeNull();
    expect(classify(EXE, null, null)).toBeNull();
    expect(classify("/download/SHA256SUMS-0.9.0.txt", CHROME, null)).toBeNull();
    expect(classify("/updates/latest.json", CHROME, null)).toBeNull();
  });
});

/** A fake D1 that keeps the totals in a map, and can start without its table. */
function fakeDb(hasTable = true) {
  const totals = new Map<string, number>();
  const sql: string[] = [];
  let table = hasTable;
  const db: CountDb = {
    prepare: (s) => ({
      bind: (...v) => ({
        run: async () => {
          sql.push(s);
          if (s === CREATE_SQL) table = true;
          else if (s === UPSERT_SQL) {
            if (!table) throw new Error("no such table: hit");
            const key = v.join("|");
            totals.set(key, (totals.get(key) ?? 0) + 1);
          }
        },
      }),
    }),
  };
  return { db, totals, sql };
}

describe("record", () => {
  const now = new Date("2026-12-10T23:30:00Z");
  it("adds to the day's total", async () => {
    const { db, totals } = fakeDb();
    await record(db, { kind: "download", version: "0.9.0" }, "GB", now);
    await record(db, { kind: "download", version: "0.9.0" }, "GB", now);
    expect([...totals]).toEqual([["2026-12-10|download|0.9.0|GB", 2]]);
  });
  it("makes the table the first time", async () => {
    const { db, totals, sql } = fakeDb(false);
    await record(db, { kind: "update-check", version: "" }, undefined, now);
    expect(sql).toEqual([UPSERT_SQL, CREATE_SQL, UPSERT_SQL]);
    expect([...totals]).toEqual([["2026-12-10|update-check||", 1]]);
  });
});

function context(path: string, ua: string, db?: CountDb, status = 200) {
  const waits: Promise<unknown>[] = [];
  const request = new Request(`https://fmcompanion.pages.dev${path}`, { headers: { "user-agent": ua } });
  const ctx: CountContext = {
    request: Object.assign(request, { cf: { country: "IN" } }),
    env: { DB: db },
    next: async () => new Response("file", { status }),
    waitUntil: (p) => void waits.push(p),
  };
  return { ctx, waits };
}

describe("countAndServe", () => {
  it("serves the file and counts it afterwards", async () => {
    const { db, totals } = fakeDb();
    const { ctx, waits } = context(EXE, CHROME, db);
    const res = await countAndServe(ctx);
    expect(await res.text()).toBe("file");
    await Promise.all(waits);
    expect(totals.size).toBe(1);
  });
  it("serves the file without a database, and counts nothing that failed", async () => {
    expect(await (await countAndServe(context(EXE, CHROME).ctx)).text()).toBe("file");
    const { db, totals } = fakeDb();
    const missing = context(EXE, CHROME, db, 404);
    expect((await countAndServe(missing.ctx)).status).toBe(404);
    expect(missing.waits).toHaveLength(0);
    expect(totals.size).toBe(0);
  });
  it("still serves the file when counting throws", async () => {
    const broken: CountDb = { prepare: () => { throw new Error("down"); } };
    const { ctx, waits } = context(EXE, CHROME, broken);
    expect((await countAndServe(ctx)).status).toBe(200);
    await expect(Promise.all(waits)).resolves.toBeDefined();
  });
});
