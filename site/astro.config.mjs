// @ts-check
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://fmcompanion.pages.dev",
  trailingSlash: "ignore",
  build: { format: "directory" },
  // Astro 7 defaults to "jsx", which drops the space at a line break between text and a tag
  // ("Click\n<strong>More info</strong>" became "ClickMore info"); true keeps Astro 5's whitespace.
  compressHTML: true,
});
