import { defineCollection, z } from "astro:content";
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
