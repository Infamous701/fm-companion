// /updates/latest.json: what the app's updater reads (app/src-tauri/src/updater.rs). Built only when a listed release
// has a signed installer; until then the address is a 404 and the app says it could not check.
import type { APIRoute, GetStaticPaths } from "astro";
import { loadDownloads, loadReleases, updateManifest } from "../../lib/releases";

/** The site's address from astro.config.mjs, for the installer's full URL. */
const SITE = import.meta.env.SITE;

export const getStaticPaths: GetStaticPaths = () => {
  const manifest = updateManifest(loadReleases(), loadDownloads(), SITE);
  return manifest ? [{ params: { file: "latest.json" }, props: { manifest } }] : [];
};

export const GET: APIRoute = ({ props }) =>
  new Response(JSON.stringify(props.manifest, null, 2), { headers: { "Content-Type": "application/json" } });
