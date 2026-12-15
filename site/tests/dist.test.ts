import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { SUPPORT_URL, feedbackUrl } from "../src/lib/links";
import { downloadOffer, loadDownloads, loadReleases } from "../src/lib/releases";

export const DIST = join(__dirname, "..", "dist");
const built = existsSync(join(DIST, "index.html"));

/** Every built HTML page, relative to dist/. */
export function pages(dir = DIST, base = ""): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    const rel = base ? `${base}/${name}` : name;
    if (statSync(path).isDirectory()) return name === "_astro" ? [] : pages(path, rel);
    return name.endsWith(".html") ? [rel] : [];
  });
}

export function html(page: string): string {
  return readFileSync(join(DIST, page), "utf8");
}

describe.skipIf(!built)("built site (run `npm run build` first)", () => {
  it.each(["index.html", "404.html"])("%s carries the shared footer and head", (page) => {
    const text = html(page);
    for (const needle of [
      "FMSuperScout",
      "tdg6661",
      "edgardavids8",
      "not affiliated with Sports Interactive or SEGA",
      feedbackUrl("bug").replace(/&/g, "&amp;"),
      SUPPORT_URL,
      '<meta name="viewport"',
    ]) {
      expect(text, needle).toContain(needle);
    }
  });

  it("loads no third-party scripts", () => {
    for (const page of pages()) expect(html(page), page).not.toMatch(/<script[^>]+src="https?:/);
  });
});

it("dist tests are not silently skipped in CI", () => {
  if (process.env.CI) expect(built, "dist/ missing: run npm run build before npm test").toBe(true);
});

// What the pages should offer depends on the releases listed and the files CI prepared for this build.
const offer = downloadOffer(loadReleases(), loadDownloads());

describe.skipIf(!built || offer !== null)("downloads before the first release", () => {
  it.each(["index.html", "download/index.html"])("%s says Coming soon and links no installer", (page) => {
    const text = html(page);
    expect(text).toContain("Coming soon");
    expect(text).not.toContain('href="/download/');
  });
});

describe.skipIf(!built || offer === null)("downloads once a release is offered", () => {
  it.each(["index.html", "download/index.html"])("%s links the offered installer", (page) => {
    const text = html(page);
    expect(text).toContain(`href="/download/${offer!.exe.name}"`);
    expect(text).not.toContain("Coming soon");
    if (offer!.release.prerelease) expect(text).toContain("Beta");
  });

  it("puts the files and checksums on a sticky card", () => {
    const text = html("download/index.html");
    const card = text.slice(text.indexOf('class="sticky'));
    expect(text).toContain('class="sticky');
    expect(card).toContain("SHA-256");
    expect(card).toContain(offer!.exe.sha256);
  });
});

/** Frontmatter fields of every Markdown file in a content folder. */
function frontmatter(folder: string): Record<string, string>[] {
  const dir = join(__dirname, "..", "src", "content", folder);
  return readdirSync(dir)
    .filter((f) => f.endsWith(".md"))
    .map((f) => {
      const head = readFileSync(join(dir, f), "utf8").split(/^---\s*$/m)[1] ?? "";
      return Object.fromEntries(
        [...head.matchAll(/^(\w+):\s*(.*)$/gm)].map((m) => [m[1], m[2].trim().replace(/^"(.*)"$/, "$1")]),
      );
    });
}

describe.skipIf(!built)("features and changelog", () => {
  it("lists every feature group in order", () => {
    const text = html("features/index.html");
    const titles = frontmatter("features")
      .sort((a, b) => Number(a.order) - Number(b.order))
      .map((f) => f.title.replace(/&/g, "&amp;").replace(/'/g, "&#39;"));
    expect(titles.length).toBeGreaterThanOrEqual(8);
    const at = titles.map((t) => text.indexOf(t));
    expect(at.every((i) => i >= 0), JSON.stringify(titles)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
  });

  it("leaves draft changelog entries out", () => {
    const text = html("changelog/index.html");
    for (const entry of frontmatter("changelog")) {
      if (entry.draft === "true") expect(text).not.toContain(`id="v${entry.version}"`);
      else expect(text).toContain(`id="v${entry.version}"`);
    }
  });

  it("gives every image alt text", () => {
    for (const page of pages()) {
      for (const tag of html(page).match(/<img\b[^>]*>/g) ?? []) {
        expect(tag, page).toMatch(/\balt="[^"]*"/);
        if (!/\baria-hidden="true"|\brole="presentation"|class="[^"]*\bdecor\b/.test(tag) && !tag.includes('src="/favicon.png"')) {
          expect(tag, page).not.toMatch(/\balt=""/);
        }
      }
    }
  });
});

export const FAQ_QUESTIONS = [
  "Is it safe? Can it change or corrupt my save?",
  "Why does Windows warn me when I install it?",
  "What happens after a Football Manager update?",
  "Does it work with Steam, Epic and Xbox / Game Pass?",
  "Where does it keep its data?",
  "Why don't I see player photos?",
  "How do I report a bug?",
];

describe.skipIf(!built)("home page and FAQ", () => {
  it("puts the hero, download, safety strip and features in that order", () => {
    const text = html("index.html");
    const order = ["<h1", "download-cta", 'class="safety', 'class="feature'].map((n) => text.indexOf(n));
    expect(order.every((i) => i >= 0), JSON.stringify(order)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
  });

  it("says the app is read-only, offline and unsigned", () => {
    const text = html("index.html");
    const start = text.indexOf('class="safety"');
    const strip = text.slice(start, text.indexOf("</section>", start)).toLowerCase();
    expect(start).toBeGreaterThanOrEqual(0);
    for (const word of ["read-only", "offline", "smartscreen"]) expect(strip, word).toContain(word);
  });

  it("answers every FAQ question", () => {
    const headings = [...html("faq/index.html").matchAll(/<h2[^>]*>([^<]*)<\/h2>/g)].map((m) =>
      m[1].replace(/&#39;/g, "'"),
    );
    for (const q of FAQ_QUESTIONS) expect(headings).toContain(q);
  });

  it("says the app reads game files but never changes them (it does read the stats file)", () => {
    const safe = (html("faq/index.html").split('id="safe"')[1]?.split("</section>")[0] ?? "").replace(/\s+/g, " ");
    expect(safe).not.toMatch(/never touches/);
    expect(safe).toMatch(/never changes your save files or any game file/);
  });

  it("gives every page a title and description", () => {
    for (const page of pages()) {
      expect(html(page), page).toMatch(/<title>[^<]+<\/title>/);
      expect(html(page), page).toMatch(/<meta name="description" content="[^"]+"/);
    }
  });
});

/** Text of every element whose class list includes `hand`, tags stripped. */
export function handTexts(text: string): string[] {
  return [...text.matchAll(/<(\w+)[^>]*class="[^"]*\bhand\b[^"]*"[^>]*>([\s\S]*?)<\/\1>/g)].map((m) =>
    m[2].replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim(),
  );
}

describe.skipIf(!built)("tactics board home", () => {
  it("opens with the team talk and the headline", () => {
    const text = html("index.html");
    expect(text).toMatch(/today(?:'|&#39;)s team talk/);
    expect(text).toContain("Know your squad better than your assistant does.");
  });

  it("draws the pitch in the hero", () => {
    const text = html("index.html");
    const hero = text.slice(text.indexOf('class="hero'), text.indexOf('class="safety'));
    expect(hero).toMatch(/<svg\b/);
  });

  it("makes the safety strip three sticky notes", () => {
    const text = html("index.html");
    const start = text.indexOf('class="safety"');
    const strip = text.slice(start, text.indexOf("</section>", start));
    expect(strip.match(/class="sticky\b/g)?.length).toBe(3);
    const words = strip.replace(/<[^>]+>/g, " ").toLowerCase();
    for (const w of ["read-only", "offline", "smartscreen"]) expect(words, w).toContain(w);
  });

  it("keeps hand-writing to short accents", () => {
    for (const page of pages()) {
      for (const t of handTexts(html(page))) expect(t.length, `${page}: ${t}`).toBeLessThanOrEqual(60);
    }
  });
});

/** The HTML of every `<section class="feature ...">` on a page. */
function featureSections(text: string): { cls: string; body: string }[] {
  return [...text.matchAll(/<section class="(feature\b[^"]*)"[\s\S]*?<\/section>/g)].map((m) => ({ cls: m[1], body: m[0] }));
}

describe.skipIf(!built)("feature sections on the board", () => {
  it("gives every highlighted section a picture or a chalk diagram", () => {
    const sections = featureSections(html("index.html"));
    expect(sections.length).toBeGreaterThanOrEqual(4);
    for (const s of sections) expect(s.body).toMatch(/<img\b|<svg\b/);
  });

  it("alternates the sections", () => {
    for (const page of ["index.html", "features/index.html"]) {
      featureSections(html(page)).forEach((s, i) => expect(/\bflip\b/.test(s.cls), `${page} #${i}`).toBe(i % 2 === 1));
    }
  });

  it("shows at most three bullets per section on the home page, all of them on Features", () => {
    for (const s of featureSections(html("index.html"))) expect(s.body.match(/<li\b/g)?.length ?? 0).toBeLessThanOrEqual(3);
    const all = featureSections(html("features/index.html")).map((s) => s.body.match(/<li\b/g)?.length ?? 0);
    expect(Math.max(...all)).toBeGreaterThan(3);
  });
});

describe.skipIf(!built)("inner pages on the board", () => {
  it.each(["features/index.html", "download/index.html", "changelog/index.html", "faq/index.html", "404.html"])(
    "%s has a hand-written kicker",
    (page) => expect(handTexts(html(page)).length).toBeGreaterThan(0),
  );

  it("gives the FAQ chalk headings", () => {
    const main = html("faq/index.html").split("<main>")[1]?.split("</main>")[0] ?? "";
    const headings = [...main.matchAll(/<h2\b[^>]*>/g)].map((m) => m[0]);
    expect(headings.length).toBeGreaterThanOrEqual(FAQ_QUESTIONS.length);
    for (const h of headings) expect(h).toContain("chalk-h");
  });
});

describe.skipIf(!built)("icons", () => {
  /** Every local file a page's head points at for icons and link previews. */
  const ICONS = ["/favicon.png", "/favicon-32.png", "/favicon-16.png", "/apple-touch-icon.png", "/og-image.png"];

  it("gives every page the small tab icons, the phone icon and a link-preview image", () => {
    for (const page of pages()) {
      const text = html(page);
      expect(text, page).toMatch(/<link rel="icon" type="image\/png" sizes="32x32" href="\/favicon-32.png"/);
      expect(text, page).toMatch(/<link rel="icon" type="image\/png" sizes="16x16" href="\/favicon-16.png"/);
      expect(text, page).toMatch(/<link rel="apple-touch-icon" sizes="180x180" href="\/apple-touch-icon.png"/);
      expect(text, page).toContain('<meta property="og:image" content="https://fmcompanion.pages.dev/og-image.png"');
    }
  });

  it("ships every icon file it points at", () => {
    for (const icon of ICONS) expect(existsSync(join(DIST, icon)), icon).toBe(true);
  });

  it("shows the full icon on the download page", () => {
    expect(html("download/index.html")).toMatch(/<img[^>]*alt="FM Companion icon"/);
  });

  it("shows the interactive theme showcase on the home and features pages", () => {
    for (const page of ["index.html", "features/index.html"]) {
      const text = html(page);
      expect(text, page).toContain("data-theme-showcase");
      for (const label of ["Tactics Board", "Void", "Frost", "Whiteboard Gold", "Warm Paper", "Daylight Pitch"]) {
        expect(text, `${page}: ${label}`).toContain(label);
      }
      expect(text.match(/role="tab"/g)?.length).toBe(6);
      expect(text.match(/role="tabpanel"/g)?.length).toBe(6);
    }
  });
});
