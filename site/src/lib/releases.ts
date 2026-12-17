/** Releases offered on the site and the installer files CI prepared for them. */
import releasesJson from "../data/releases.json";
import defaultDownloads from "../data/downloads.default.json";

/** One entry of src/data/releases.json, added by hand with each release. */
export type Release = {
  version: string;
  /** YYYY-MM-DD */
  date: string;
  prerelease: boolean;
  /** Game versions it reads, e.g. "FM27 27.0–27.1". */
  fm: string;
  /** Short highlights shown in the in-app update banner (optional). */
  notes?: string[];
};

export type FileInfo = {
  name: string;
  bytes: number;
  sha256: string;
  /** The app updater's signature of this installer (the release's .sig file), when the release build made one. */
  signature?: string;
};

/** Written by scripts/prepare-downloads.mjs at deploy time, keyed by version. */
/** Only the NSIS installer is offered: the app updates itself with it, so an .msi install would end up as two copies. */
export type Downloads = Record<string, { exe?: FileInfo; sums?: string }>;

type Parsed = { nums: number[]; pre: (number | string)[] | null };

function parse(version: string): Parsed {
  const [core, pre] = version.split("-", 2) as [string, string | undefined];
  return {
    nums: core.split(".").map(Number),
    pre: pre === undefined ? null : pre.split(".").map((p) => (/^\d+$/.test(p) ? Number(p) : p)),
  };
}

/** Semantic-version order: numeric parts as numbers, a prerelease below its release. */
export function compareVersions(a: string, b: string): number {
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < Math.max(pa.nums.length, pb.nums.length); i++) {
    const d = (pa.nums[i] ?? 0) - (pb.nums[i] ?? 0);
    if (d !== 0) return d;
  }
  if (!pa.pre || !pb.pre) return pa.pre ? -1 : pb.pre ? 1 : 0;
  for (let i = 0; i < Math.max(pa.pre.length, pb.pre.length); i++) {
    const x = pa.pre[i];
    const y = pb.pre[i];
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    if (x === y) continue;
    if (typeof x === "number" && typeof y === "number") return x - y;
    if (typeof x === "number") return -1;
    if (typeof y === "number") return 1;
    return x < y ? -1 : 1;
  }
  return 0;
}

const newestFirst = (list: Release[]) => [...list].sort((a, b) => compareVersions(b.version, a.version));

/** The release the download button offers: the newest full release, else the newest prerelease. */
export function latestRelease(releases: Release[]): Release | null {
  const sorted = newestFirst(releases);
  return sorted.find((r) => !r.prerelease) ?? sorted[0] ?? null;
}

/** What the download button offers: by latestRelease's rule, among the releases whose installer was prepared. */
export function downloadOffer(releases: Release[], downloads: Downloads): { release: Release; exe: FileInfo } | null {
  const release = latestRelease(releases.filter((r) => downloads[r.version]?.exe));
  return release ? { release, exe: downloads[release.version]!.exe! } : null;
}

/** What the app's updater reads at /updates/latest.json (Tauri's static update format). */
export type UpdateManifest = {
  version: string;
  notes: string;
  pub_date: string;
  platforms: Record<"windows-x86_64", { signature: string; url: string }>;
};

/**
 * The version the app is offered: by latestRelease's rule (as the download button), among the releases whose installer
 * carries an updater signature; null when none does. `site` is the site's address, for the installer's full URL.
 */
export function updateManifest(releases: Release[], downloads: Downloads, site: string): UpdateManifest | null {
  const release = latestRelease(releases.filter((r) => downloads[r.version]?.exe?.signature));
  if (!release) return null;
  const exe = downloads[release.version]!.exe!;
  const changelog = `What's new: ${new URL("/changelog/", site).href}`;
  const notes =
    release.notes && release.notes.length > 0
      ? `${release.notes.map((line) => `- ${line}`).join("\n")}\n${changelog}`
      : changelog;
  return {
    version: release.version,
    notes,
    pub_date: `${release.date}T00:00:00Z`,
    platforms: { "windows-x86_64": { signature: exe.signature!, url: new URL(downloadHref(exe.name), site).href } },
  };
}

/** Every release except `latest`, newest first. */
export function olderReleases(releases: Release[], latest: Release | null): Release[] {
  return newestFirst(releases).filter((r) => r.version !== latest?.version);
}

export function installerName(version: string): string {
  return `fm-companion-${version}-setup.exe`;
}

export function downloadHref(name: string): string {
  return `/download/${name}`;
}

export function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function loadReleases(): Release[] {
  return releasesJson as Release[];
}

/** The generated download list when CI wrote one, otherwise none. */
export function loadDownloads(): Downloads {
  const generated = import.meta.glob<Downloads>("../data/downloads.generated.json", { eager: true, import: "default" });
  return Object.values(generated)[0] ?? (defaultDownloads as Downloads);
}
