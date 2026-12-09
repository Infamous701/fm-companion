import { defineCollection } from "astro:content";
import { z } from "astro/zod";
import { glob } from "astro/loaders";

const features = defineCollection({
  loader: glob({ pattern: "*.md", base: "./src/content/features" }),
  schema: ({ image }) =>
    z.object({
      title: z.string(),
      order: z.number(),
      summary: z.string(),
      highlight: z.boolean().default(false),
      image: image().optional(),
      imageAlt: z.string().optional(),
      /** More screenshots of the same feature, shown small under the text on the Features page. */
      more: z.array(z.object({ image: image(), alt: z.string(), caption: z.string() })).default([]),
      diagram: z.enum(["search", "profile", "compare", "squad", "list"]).default("list"),
    }),
});

const changelog = defineCollection({
  loader: glob({ pattern: "*.md", base: "./src/content/changelog" }),
  schema: z.object({
    version: z.string(),
    date: z.coerce.date(),
    draft: z.boolean().default(false),
  }),
});

export const collections = { features, changelog };
