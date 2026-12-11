// Counts installer downloads (privately, see src/lib/count.ts and docs/site-analytics.md), then serves the file.
import { countAndServe, type CountContext } from "../../src/lib/count";

export const onRequestGet = (ctx: CountContext) => countAndServe(ctx);
