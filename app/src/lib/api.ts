// The UI's only way to the data: one typed function per Tauri command. The types come from
// bindings.ts, which is generated from the Rust types (cargo test -p fm-app --test bindings).

import { invoke } from "@tauri-apps/api/core";
import type { AppSummary } from "./../bindings";

/** A command failed: the message is already written for the user. */
export class ApiError extends Error {}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    throw new ApiError(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  }
}

export const api = {
  summary: () => call<AppSummary>("summary"),
};
