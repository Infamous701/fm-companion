// @ts-check
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://fm-companion-4a8.pages.dev",
  trailingSlash: "ignore",
  build: { format: "directory" },
});
