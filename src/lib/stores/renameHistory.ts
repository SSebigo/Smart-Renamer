import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import type { RenameEntry } from "$lib/types";

type HistoryMap = Map<string, RenameEntry>;

const renamedSet = writable<HistoryMap>(new Map());

export const isRenamed = {
  subscribe: renamedSet.subscribe,
};

export async function loadHistory() {
  try {
    const entries = await invoke<RenameEntry[]>("get_rename_history");
    const map: HistoryMap = new Map();
    for (const entry of entries) {
      map.set(entry.old_path, entry);
    }
    renamedSet.set(map);
  } catch {}
}

export function addEntry(oldPath: string, newPath: string) {
  renamedSet.update((map) => {
    const next = new Map(map);
    next.set(oldPath, {
      old_path: oldPath,
      new_path: newPath,
      timestamp: new Date().toISOString().slice(0, 19).replace("T", " "),
      naming_scheme: "",
    });
    return next;
  });
}

export async function clearHistory() {
  try {
    await invoke("clear_rename_history");
    renamedSet.set(new Map());
  } catch {}
}
