// The app's one update store, wired to the Rust commands and the download-progress event (see updates.ts).

import { listen } from "@tauri-apps/api/event";
import type { UpdateProgress } from "../bindings";
import { api } from "./api";
import { createUpdateStore } from "./updates";

export const updates = createUpdateStore({
  check: () => api.updateCheck(),
  install: () => api.updateInstall(),
});

void listen<UpdateProgress>("update-progress", (e) => updates.progress(e.payload));
