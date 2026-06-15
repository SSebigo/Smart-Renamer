<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import type { SortEntry } from "$lib/types";

  let sourceFolder = $state("");
  let loading = $state(false);
  let error = $state("");
  let mode = $state<"existing" | "suggest">("suggest");
  let extensions = $state(["pdf"]);
  let entries = $state<SortEntry[]>([]);
  let existingFolders = $state<string[]>([]);
  let resultMessage = $state("");

  async function selectFolder() {
    const selected = await open({ directory: true });
    if (!selected) return;
    const path = typeof selected === "string" ? selected : (selected as { path: string }).path;
    sourceFolder = path;
    entries = [];
    error = "";
    resultMessage = "";

    try {
      const folders = await invoke<string[]>("list_subfolders", { folderPath: path });
      existingFolders = folders;
    } catch {}
  }

  async function analyzeFiles() {
    if (!sourceFolder) return;
    loading = true;
    error = "";
    entries = [];
    resultMessage = "";
    try {
      const results = await invoke<SortEntry[]>("sort_files", {
        sourceFolder,
        mode,
        existingFolders: mode === "existing" ? existingFolders : [],
        extensions,
      });
      entries = results.filter((e) => e.target_folder);
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  function updateEntry(index: number, folder: string) {
    entries = entries.map((e, i) => (i === index ? { ...e, target_folder: folder } : e));
  }

  async function execute() {
    loading = true;
    error = "";
    resultMessage = "";
    try {
      const toExecute = entries.filter((e) => e.target_folder.trim());
      const results = await invoke<SortEntry[]>("execute_sort", { entries: toExecute });
      const success = results.filter((r) => r.reason.startsWith("Moved")).length;
      const failed = results.length - success;
      resultMessage = `Moved ${success} files`;
      if (failed > 0) resultMessage += `, ${failed} failed`;
      entries = results;
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }
</script>

<div class="sort-panel">
  <div class="toolbar">
    <button class="primary" onclick={selectFolder}>
      {sourceFolder ? "Change Folder" : "Select Source Folder"}
    </button>
    {#if sourceFolder && entries.length === 0}
      <button onclick={analyzeFiles} disabled={loading}>
        {loading ? "Analyzing with LLM..." : "Analyze & Sort"}
      </button>
    {/if}
    {#if entries.length > 0}
      <button class="primary" onclick={execute} disabled={loading}>
        {loading ? "Moving files..." : "Execute Sort"}
      </button>
    {/if}
  </div>

  {#if sourceFolder}
    <div class="folder-path">{sourceFolder}</div>
  {/if}

  {#if existingFolders.length > 0}
    <div class="mode-selector">
      <label>
        <input type="radio" bind:group={mode} value="existing" />
        Sort into existing subfolders ({existingFolders.length} found)
      </label>
      <label>
        <input type="radio" bind:group={mode} value="suggest" />
        Suggest new folder structure
      </label>
    </div>
  {/if}

  {#if error}
    <div class="error-msg">{error}</div>
  {/if}

  {#if resultMessage}
    <div class="result-msg">{resultMessage}</div>
  {/if}

  {#if entries.length > 0}
    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>File</th>
            <th>Target Folder</th>
            <th>Reason</th>
          </tr>
        </thead>
        <tbody>
          {#each entries as entry, i}
            <tr>
              <td class="file-cell" title={entry.file_path}>{entry.file_path.split("/").pop() ?? entry.file_path}</td>
              <td class="folder-cell">
                <input
                  type="text"
                  value={entry.target_folder}
                  oninput={(e) => updateEntry(i, (e.target as HTMLInputElement).value)}
                />
              </td>
              <td class="reason-cell">{entry.reason}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<style>
  .sort-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    gap: 10px;
    padding-bottom: 16px;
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

  .folder-path {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
    padding-bottom: 12px;
    word-break: break-all;
    text-transform: uppercase;
  }

  .mode-selector {
    display: flex;
    gap: 20px;
    padding-bottom: 16px;
    font-size: 13px;
    font-weight: 700;
  }

  .mode-selector label {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    color: var(--text);
    text-transform: uppercase;
  }

  .mode-selector input[type="radio"] {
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

  .result-msg {
    margin-bottom: 16px;
    padding: 12px;
    background: var(--color-tertiary);
    border: 2px solid var(--color-black);
    border-radius: 0;
    color: var(--color-black);
    font-size: 13px;
    font-weight: 700;
    box-shadow: var(--shadow-sm);
  }

  .table-wrap {
    flex: 1;
    overflow: auto;
    border: 2px solid var(--color-black);
    box-shadow: var(--shadow-sm);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  thead {
    position: sticky;
    top: 0;
    z-index: 1;
  }

  th {
    background: var(--color-primary);
    padding: 10px 14px;
    text-align: left;
    font-weight: 700;
    color: var(--color-black);
    border-bottom: 2px solid var(--color-black);
    border-right: 2px solid var(--color-black);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  th:last-child {
    border-right: none;
  }

  td {
    padding: 10px 14px;
    border-bottom: 2px solid var(--color-black);
    border-right: 2px solid var(--color-black);
  }

  td:last-child {
    border-right: none;
  }

  tr:last-child td {
    border-bottom: none;
  }

  .file-cell {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: 'Space Grotesk', monospace;
    font-size: 12px;
    font-weight: 700;
  }

  .folder-cell input {
    width: 160px;
    padding: 6px 10px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    font-size: 12px;
    font-family: 'Space Grotesk', monospace;
    background: var(--bg-input);
    color: var(--text);
    outline: none;
    box-shadow: var(--shadow-sm);
  }

  .folder-cell input:focus {
    background: var(--color-white);
    box-shadow: var(--shadow);
  }

  .reason-cell {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-muted);
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
