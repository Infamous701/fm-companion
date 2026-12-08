// @ts-check
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://fm-companion.pages.dev",
  trailingSlash: "ignore",
  build: { format: "directory" },
});
