<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { get } from "svelte/store";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { filesStore, addFiles } from "$lib/stores/files";
  import { isRenamed } from "$lib/stores/renameHistory";
  import { settings } from "$lib/stores/settings";
  import type { FileInfo, FileState } from "$lib/types";
  import FileCard from "./FileCard.svelte";

  let loading = $state(false);
  let error = $state("");
  let batchRunning = $state(false);
  let scanCount = $state(0);
  let scanPath = $state("");
  let skipRenamed = $state(true);

  async function selectFiles() {
    try {
      const selected = await open({
        multiple: true,
        filters: [{ name: "Documents", extensions: ["pdf"] }],
      });
      if (!selected) return;
      const paths = extractPaths(selected);
      if (paths.length === 0) return;
      await loadFiles(paths);
    } catch (e) {
      error = String(e);
    }
  }

  async function selectFolder() {
    try {
      const selected = await open({ directory: true });
      if (!selected) return;
      const folderPath = typeof selected === "string" ? selected : (selected as { path: string }).path;
      loading = true;
      error = "";
      scanCount = 0;
      scanPath = "";

      const unlisten = await listen<{ count: number; path: string }>(
        "scan-progress",
        (event) => {
          scanCount = event.payload.count;
          scanPath = event.payload.path;
        }
      );

      try {
        const infos = await invoke<FileInfo[]>("scan_folder", {
          folderPath,
          extensions: ["pdf"],
        });
        const states = buildFileStates(infos);
        addFiles(states);
      } catch (e) {
        error = String(e);
      }

      unlisten();
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  async function loadFiles(paths: string[]) {
    loading = true;
    error = "";
    try {
      const infos = await invoke<FileInfo[]>("analyze_files", { paths });
      const states = buildFileStates(infos);
      addFiles(states);
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  function extractPaths(selected: unknown): string[] {
    if (typeof selected === "string") return [selected];
    if (Array.isArray(selected)) {
      return selected.map((f) => {
        if (typeof f === "string") return f;
        if (f && typeof f === "object" && "path" in f) return String((f as { path: string }).path);
        return String(f);
      });
    }
    if (selected && typeof selected === "object" && "path" in selected) {
      return [String((selected as { path: string }).path)];
    }
    return [];
  }

  function buildFileStates(infos: FileInfo[]): FileState[] {
    const renamed = get(isRenamed);
    return infos.map((f) => {
      const entry = renamed.get(f.path);
      if (entry) {
        return {
          file: f,
          suggestion: null,
          attempt: 0,
          status: "pending" as const,
          error: null,
          newPath: null,
          previouslyRenamed: true,
          previousNewPath: entry.new_path,
        };
      }
      return {
        file: f,
        suggestion: null,
        attempt: 0,
        status: "pending" as const,
        error: null,
        newPath: null,
        previouslyRenamed: false,
        previousNewPath: null,
      };
    });
  }

  function updateFile(path: string, update: Partial<FileState>) {
    filesStore.update((prev) =>
      prev.map((f) => (f.file.path === path ? { ...f, ...update } : f))
    );
  }

  async function getAllSuggestions() {
    batchRunning = true;
    const maxParallel = get(settings).max_parallel;
    const workers = Array.from({ length: maxParallel }, () => worker());
    await Promise.all(workers);
    batchRunning = false;
  }

  async function worker() {
    while (true) {
      const path = claimNextPending();
      if (!path) break;

      const snapshot = get(filesStore);
      const entry = snapshot.find((f) => f.file.path === path);
      if (!entry) continue;

      try {
        for (let attempt = 0; attempt < 3; attempt++) {
          try {
            const suggestion = await invoke<string>("suggest_name", {
              filePath: path,
              attempt,
              previousSuggestion: null,
            });
            updateFile(path, { suggestion, attempt, status: "reviewing" });
            break;
          } catch (e) {
            if (attempt === 2) throw e;
          }
        }
      } catch (e) {
        updateFile(path, { error: String(e), status: "failed" });
      }
    }
  }

  function claimNextPending(): string | null {
    let path: string | null = null;
    filesStore.update((prev) => {
      const idx = prev.findIndex((f) => {
        if (f.status !== "pending") return false;
        if (skipRenamed && f.previouslyRenamed) return false;
        return true;
      });
      if (idx === -1) return prev;
      path = prev[idx].file.path;
      const updated = [...prev];
      updated[idx] = { ...updated[idx], status: "processing" as const };
      return updated;
    });
    return path;
  }
</script>

<div class="file-list">
  <div class="toolbar">
    <button class="primary" onclick={selectFiles} disabled={loading}>
      {loading ? "Analyzing..." : "Select Files"}
    </button>
    <button onclick={selectFolder} disabled={loading}>
      {loading ? (scanCount > 0 ? `Scanning... ${scanCount} files` : "Scanning...") : "Select Folder"}
    </button>
    {#if $filesStore.some((f) => f.status === "pending")}
      <button onclick={getAllSuggestions} disabled={batchRunning}>
        {batchRunning ? "Running..." : "Get All Suggestions"}
      </button>
    {/if}
    <label class="skip-label">
      <input type="checkbox" bind:checked={skipRenamed} />
      Skip previously renamed
    </label>
  </div>

  {#if error}
    <div class="error-msg">{error}</div>
  {/if}

  {#if loading && scanCount > 0}
    <div class="scan-progress">
      <div class="scan-bar">
        <div class="scan-bar-fill"></div>
      </div>
      <div class="scan-info">
        <span>{scanCount} file{scanCount !== 1 ? "s" : ""} found</span>
        <span class="scan-path">{scanPath}</span>
      </div>
    </div>
  {/if}

  {#if $filesStore.length === 0}
    <div class="empty">
      <p>No files selected.</p>
      <p class="hint">Click "Select Files" or "Select Folder" to get started.</p>
    </div>
  {:else}
    <div class="summary">
      {$filesStore.length} files &middot;
      {$filesStore.filter((f) => f.status === "pending").length} pending &middot;
      {$filesStore.filter((f) => f.status === "reviewing").length} reviewing &middot;
      {$filesStore.filter((f) => f.status === "renamed").length} renamed
    </div>
    <div class="cards">
      {#each $filesStore as fileState (fileState.file.path)}
        <FileCard {fileState} />
      {/each}
    </div>
  {/if}
</div>

<style>
  .file-list {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    gap: 10px;
    padding: 0 0 16px 0;
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  button {
    padding: 10px 18px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    background: var(--bg-input);
    color: var(--text);
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    font-family: inherit;
    text-transform: uppercase;
    box-shadow: var(--shadow-sm);
  }

  button:hover {
    background: var(--bg-accent);
    box-shadow: var(--shadow-pressed);
    transform: translate(1px, 1px);
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
    box-shadow: none;
    transform: none;
  }

  button.primary {
    background: var(--color-primary);
    border-color: var(--color-black);
    color: var(--color-black);
  }

  button.primary:hover {
    background: var(--color-primary);
    opacity: 1;
  }

  .skip-label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
    cursor: pointer;
    user-select: none;
    text-transform: uppercase;
  }

  .skip-label input[type="checkbox"] {
    width: 18px;
    height: 18px;
    border: 2px solid var(--color-black);
    accent-color: var(--color-primary);
    cursor: pointer;
  }

  .error-msg {
    margin-bottom: 16px;
    padding: 12px;
    background: var(--color-secondary);
    border: 2px solid var(--color-black);
    border-radius: 0;
    color: var(--color-white);
    font-size: 13px;
    font-weight: 700;
    box-shadow: var(--shadow-sm);
  }

  .scan-progress {
    margin-bottom: 16px;
    padding: 12px 16px;
    background: var(--bg-card);
    border: 2px solid var(--color-black);
    border-radius: 0;
    box-shadow: var(--shadow-sm);
  }

  .scan-bar {
    height: 8px;
    background: var(--bg-accent);
    border: 2px solid var(--color-black);
    border-radius: 0;
    overflow: hidden;
  }

  .scan-bar-fill {
    height: 100%;
    width: 100%;
    background: var(--color-primary);
    border-radius: 0;
    animation: scan-pulse 1.2s ease-in-out infinite;
  }

  @keyframes scan-pulse {
    0%, 100% { opacity: 0.4; }
    50% { opacity: 1; }
  }

  .scan-info {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 10px;
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
    text-transform: uppercase;
  }

  .scan-path {
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    border: 2px dashed var(--color-black);
    padding: 40px;
    margin: 20px 0;
  }

  .empty p {
    margin: 8px 0;
    font-weight: 700;
    font-size: 16px;
    text-transform: uppercase;
  }

  .hint {
    font-size: 14px;
    font-weight: 500;
    text-transform: uppercase;
  }

  .summary {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
    padding-bottom: 16px;
    flex-shrink: 0;
    text-transform: uppercase;
    letter-spacing: 0.3px;
  }

  .cards {
    display: flex;
    flex-direction: column;
    gap: 16px;
    overflow-y: auto;
    flex: 1;
  }
</style>
