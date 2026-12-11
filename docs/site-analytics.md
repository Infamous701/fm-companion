# Website analytics

Private numbers for us, not shown anywhere on the site. Two parts.

## 1. Downloads and update checks (D1)

Two Cloudflare Pages Functions sit in front of the site's files:

- `site/functions/download/[file].ts`: the installers, `/download/fm-companion-<version>-setup.exe`
- `site/functions/updates/[file].ts`: the updater's manifest, `/updates/latest.json`

Every other page is still served as a static file. Wrangler's generated `_routes.json` sends only `/download/*` and
`/updates/*` to the functions. Each function serves the file first and counts it afterwards (`waitUntil`), so counting never
slows or breaks a download. The logic is in `site/src/lib/count.ts`, tested by `site/tests/count.test.ts`.

What is counted, per UTC day, as totals in one table:

| `kind` | What it is |
|---|---|
| `download` | An installer downloaded from the website by a browser |
| `update-download` | An installer fetched by the app's own updater (user agent `tauri-plugin-updater/…`), i.e. someone clicked Update now |
| `update-check` | The app checking for a new version: once at every start of a release build, so roughly "app starts per day", not people |

- Only a request for the whole file, or for its first part, is counted. A resumed download or a download manager's later
  parts are not.
- Bots, scripts (curl, wget, python…) and requests with no user agent are not counted. Nor is a browser opening
  `latest.json`.
- **Nothing about the visitor is kept.** There is no IP address, no user agent and no cookie, only the day, the kind, the
  version and the country Cloudflare names (`request.cf.country`).

The table, made by the function on its first count:

```sql
CREATE TABLE hit (day TEXT, kind TEXT, version TEXT, country TEXT, n INTEGER, PRIMARY KEY (day, kind, version, country));
```

### Setting it up (once, in the Cloudflare dashboard)

Until the binding exists, the functions just serve the files and count nothing, so deploying before this step is safe.

1. **Storage & Databases > D1 > Create database.** Name it `fmc-analytics`.
2. **Workers & Pages > fmcompanion > Settings > Bindings > Add > D1 database.** Set the variable name to `DB` (exactly)
   and the database to `fmc-analytics`, for **Production**.
3. Redeploy so the binding takes effect: re-run the latest "Website" workflow (Actions > Website > Run workflow), or
   merge any site change.

### Reading the numbers

Open **D1 > fmc-analytics > Console** and run a query:

```sql
-- downloads from the website, per version
SELECT version, SUM(n) FROM hit WHERE kind = 'download' GROUP BY version ORDER BY version DESC;

-- everything per day
SELECT day, kind, SUM(n) FROM hit GROUP BY day, kind ORDER BY day DESC, kind;

-- downloads by country
SELECT country, SUM(n) AS n FROM hit WHERE kind = 'download' GROUP BY country ORDER BY n DESC;
```

GitHub counts its own release downloads separately:
`gh release view <tag> --json assets --jq '.assets[] | [.name, .downloadCount]'`. The site's deploy fetches each listed
installer once from GitHub, so every deploy adds one to GitHub's count.

## 2. Page visits (Cloudflare Web Analytics)

There is no code for this. **Workers & Pages > fmcompanion > Metrics > Web Analytics > Enable.** Cloudflare then adds its
small beacon to every page from the next deploy. It sets no cookies and keeps no personal data. The numbers (visits, page
views, top pages, referrers, countries, devices) are under **Analytics & Logs > Web Analytics**.

It counts page visits only, not the installer downloads, which is what part 1 is for.

## Testing locally

```
cd site
npx wrangler pages dev dist --d1 DB --port 8799
```

Put a dummy `dist/download/fm-companion-<version>-setup.exe` in place first (the real installers come from CI). Then
request it with a browser-like user agent and look in the local D1 under `.wrangler/state` (git-ignored).
