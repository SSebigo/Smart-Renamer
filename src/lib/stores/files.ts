import { writable, derived } from "svelte/store";
import type { FileState } from "$lib/types";

export const filesStore = writable<FileState[]>([]);

export const selectedCount = derived(filesStore, ($files) => $files.length);

export const pendingCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "pending").length
);

export const processingCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "processing").length
);

export const reviewingCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "reviewing").length
);

export const acceptedCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "accepted").length
);

export const renamedCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "renamed").length
);

export const rejectedCount = derived(filesStore, ($files) =>
  $files.filter((f) => f.status === "rejected" || f.status === "failed").length
);

export function addFiles(fileStates: FileState[]) {
  filesStore.update((prev) => {
    const existing = new Set(prev.map((f) => f.file.path));
    const toAdd = fileStates.filter((f) => !existing.has(f.file.path));
    return [...prev, ...toAdd];
  });
}

export function removeFile(path: string) {
  filesStore.update((prev) => prev.filter((f) => f.file.path !== path));
}

export function updateFile(path: string, update: Partial<FileState>) {
  filesStore.update((prev) =>
    prev.map((f) => (f.file.path === path ? { ...f, ...update } : f))
  );
}

export function clearFiles() {
  filesStore.set([]);
}
