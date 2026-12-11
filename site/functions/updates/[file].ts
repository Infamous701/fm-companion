// Counts the app's update checks (privately, see src/lib/count.ts and docs/site-analytics.md), then serves latest.json.
import { countAndServe, type CountContext } from "../../src/lib/count";

export const onRequestGet = (ctx: CountContext) => countAndServe(ctx);
