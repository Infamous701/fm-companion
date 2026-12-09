import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { prepareDownloads } from "../scripts/prepare-downloads.mjs";
import { installerName, type Release } from "../src/lib/releases";

const rel = (version: string): Release => ({ version, date: "2027-01-15", prerelease: true, fm: "FM27" });
const sha = (s: string) => createHash("sha256").update(s).digest("hex");

function setup(files: Record<string, string>) {
  const root = mkdtempSync(join(tmpdir(), "fmc-prepare-"));
  const sourceDir = join(root, "src");
  const outDir = join(root, "out");
  const generatedPath = join(root, "downloads.generated.json");
  mkdirSync(sourceDir);
  for (const [name, body] of Object.entries(files)) writeFileSync(join(sourceDir, name), body);
  return { sourceDir, outDir, generatedPath };
}

describe("prepareDownloads", () => {
  it("copies the installer, hashes it and writes the download list", async () => {
    const paths = setup({ "fm-companion-0.9.0-setup.exe": "0123456789" });
    const result = await prepareDownloads({ releases: [rel("0.9.0")], ...paths });

    expect(result["0.9.0"]).toEqual({
      exe: { name: installerName("0.9.0"), bytes: 10, sha256: sha("0123456789") },
      sums: "SHA256SUMS-0.9.0.txt",
    });
    expect(readFileSync(join(paths.outDir, "fm-companion-0.9.0-setup.exe"), "utf8")).toBe("0123456789");
    expect(readFileSync(join(paths.outDir, "SHA256SUMS-0.9.0.txt"), "utf8").trim().split("\n")).toEqual([
      `${sha("0123456789")}  fm-companion-0.9.0-setup.exe`,
    ]);
    expect(JSON.parse(readFileSync(paths.generatedPath, "utf8"))).toEqual(result);
  });

  it("accepts Tauri's own file name and renames it", async () => {
    const paths = setup({ "FM Companion_0.9.0_x64-setup.exe": "exe" });
    const result = await prepareDownloads({ releases: [rel("0.9.0")], ...paths });
    expect(result["0.9.0"].exe?.name).toBe("fm-companion-0.9.0-setup.exe");
    expect(readFileSync(join(paths.outDir, "fm-companion-0.9.0-setup.exe"), "utf8")).toBe("exe");
  });

  it("offers no .msi, even when a release has one (it cannot update itself)", async () => {
    const paths = setup({ "FM Companion_0.9.0_x64-setup.exe": "exe", "FM Companion_0.9.0_x64_en-US.msi": "msi" });
    const result = await prepareDownloads({ releases: [rel("0.9.0")], ...paths });
    expect(Object.keys(result["0.9.0"])).toEqual(["exe", "sums"]);
    expect(existsSync(join(paths.outDir, "fm-companion-0.9.0.msi"))).toBe(false);
    expect(readFileSync(join(paths.outDir, "SHA256SUMS-0.9.0.txt"), "utf8")).not.toContain(".msi");
  });

  it("refuses a file over the Cloudflare Pages limit, naming it", async () => {
    const paths = setup({ "fm-companion-0.9.0-setup.exe": "0123456789" });
    await expect(prepareDownloads({ releases: [rel("0.9.0")], ...paths, maxBytes: 5 })).rejects.toThrow(
      /fm-companion-0\.9\.0-setup\.exe.*25 MiB Cloudflare Pages limit/,
    );
  });

  it("refuses a listed release whose installer is missing", async () => {
    const paths = setup({ "fm-companion-0.9.0.msi": "x" });
    await expect(prepareDownloads({ releases: [rel("0.9.0")], ...paths })).rejects.toThrow(
      /0\.9\.0.*fm-companion-0\.9\.0-setup\.exe/,
    );
  });

  it("keeps the installer's updater signature when the release has one", async () => {
    const paths = setup({ "FM Companion_0.9.0_x64-setup.exe": "exe", "FM Companion_0.9.0_x64-setup.exe.sig": "c2lnbmF0dXJl\n" });
    const result = await prepareDownloads({ releases: [rel("0.9.0")], ...paths });
    expect(result["0.9.0"].exe?.signature).toBe("c2lnbmF0dXJl");
    const unsigned = setup({ "fm-companion-0.9.0-setup.exe": "exe" });
    expect((await prepareDownloads({ releases: [rel("0.9.0")], ...unsigned }))["0.9.0"].exe?.signature).toBeUndefined();
  });

  it("writes an empty list when nothing is released", async () => {
    const paths = setup({});
    expect(await prepareDownloads({ releases: [], ...paths })).toEqual({});
    expect(JSON.parse(readFileSync(paths.generatedPath, "utf8"))).toEqual({});
  });
});
