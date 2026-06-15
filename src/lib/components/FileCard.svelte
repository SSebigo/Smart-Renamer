<script lang="ts">
  import { updateFile, removeFile } from "$lib/stores/files";
  import { addEntry } from "$lib/stores/renameHistory";
  import { invoke } from "@tauri-apps/api/core";
  import { get } from "svelte/store";
  import { settings } from "$lib/stores/settings";
  import type { FileState } from "$lib/types";

  let { fileState }: { fileState: FileState } = $props();

  let busy = $state(false);
  let error = $state("");

  async function requestSuggestion() {
    busy = true;
    error = "";
    updateFile(fileState.file.path, { status: "processing", error: null, attempt: 0 });

    try {
      let suggestion: string;
      let attempt = 0;
      let prev: string | null = null;

      for (attempt = 0; attempt < 3; attempt++) {
        try {
          suggestion = await invoke<string>("suggest_name", {
            filePath: fileState.file.path,
            attempt,
            previousSuggestion: prev,
          });
          updateFile(fileState.file.path, { suggestion, attempt, status: "reviewing" });
          busy = false;
          return;
        } catch (e) {
          if (attempt === 2) {
            throw e;
          }
          prev = null;
        }
      }
    } catch (e) {
      error = String(e);
      updateFile(fileState.file.path, { error: String(e), status: "failed" });
    }
    busy = false;
  }

  async function retrySuggestion() {
    busy = true;
    error = "";
    updateFile(fileState.file.path, { status: "processing", error: null });

    const attempt = (fileState.attempt ?? 0) + 1;
    if (attempt >= 3) {
      updateFile(fileState.file.path, { status: "failed", error: "Max retries reached" });
      busy = false;
      return;
    }

    try {
      const suggestion = await invoke<string>("suggest_name", {
        filePath: fileState.file.path,
        attempt,
        previousSuggestion: fileState.suggestion,
      });
      updateFile(fileState.file.path, { suggestion, attempt, status: "reviewing" });
    } catch (e) {
      updateFile(fileState.file.path, { error: String(e), status: "failed" });
    }
    busy = false;
  }

  async function acceptSuggestion() {
    if (!fileState.suggestion) return;
    busy = true;
    try {
      const newPath = await invoke<string>("rename_file", {
        filePath: fileState.file.path,
        newName: fileState.suggestion,
        namingScheme: get(settings).naming_scheme,
      });
      updateFile(fileState.file.path, { status: "renamed", newPath });
      addEntry(fileState.file.path, newPath);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  async function rejectSuggestion() {
    updateFile(fileState.file.path, { status: "rejected" });
  }

  function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function statusClass(s: string): string {
    const map: Record<string, string> = {
      pending: "dim",
      processing: "busy",
      reviewing: "active",
      accepted: "ok",
      renamed: "ok",
      rejected: "warn",
      failed: "err",
    };
    return map[s] ?? "";
  }

  function statusLabel(s: string): string {
    const map: Record<string, string> = {
      pending: "Pending",
      processing: "Processing...",
      reviewing: "Review",
      renamed: "Renamed",
      rejected: "Rejected",
      failed: "Failed",
    };
    return map[s] ?? s;
  }
</script>

<div class="file-card {statusClass(fileState.status)}">
  <div class="card-header">
    <div class="file-info">
      <span class="file-icon">{fileState.file.extension.toUpperCase() || "?"}</span>
      <div>
        <div class="file-name">{fileState.file.name}.{fileState.file.extension}</div>
        <div class="file-meta">
          {formatSize(fileState.file.size)} &middot; {fileState.file.modified}
          {#if fileState.file.pdf_metadata?.page_count}
            &middot; {fileState.file.pdf_metadata.page_count} pages
          {/if}
        </div>
        {#if fileState.previouslyRenamed && fileState.previousNewPath}
          <div class="prev-renamed" title="Previously renamed to: {fileState.previousNewPath}">
            Renamed previously &rarr; {fileState.previousNewPath.split("/").pop()}
          </div>
        {/if}
      </div>
    </div>
    <div class="card-header-right">
      <span class="badge {statusClass(fileState.status)}">{statusLabel(fileState.status)}</span>
      <button class="remove-btn" onclick={() => removeFile(fileState.file.path)} title="Remove">×</button>
    </div>
  </div>

  {#if fileState.status === "pending"}
    <div class="card-actions">
      <button onclick={requestSuggestion} disabled={busy}> Get Suggestion </button>
    </div>
  {/if}

  {#if fileState.status === "processing"}
    <div class="card-body">
      <div class="spinner"></div>
      <span class="muted">Asking LLM for a name...</span>
    </div>
  {/if}

  {#if fileState.status === "reviewing" && fileState.suggestion}
    <div class="card-body">
      <div class="suggestion">
        <span class="label">Suggested:</span>
        <code>{fileState.suggestion}.{fileState.file.extension}</code>
      </div>
      <div class="attempt-info">Attempt {fileState.attempt + 1} of 3</div>
      <div class="card-actions">
        <button class="accept" onclick={acceptSuggestion} disabled={busy}> Accept & Rename </button>
        <button class="reject" onclick={rejectSuggestion} disabled={busy}> Reject </button>
        {#if fileState.attempt < 2}
          <button onclick={retrySuggestion} disabled={busy}> Try Again </button>
        {/if}
      </div>
    </div>
  {/if}

  {#if fileState.status === "rejected"}
    <div class="card-body">
      <span class="muted">Suggestion rejected.</span>
      {#if fileState.attempt < 2}
        <button onclick={retrySuggestion} disabled={busy}> Try Again ({3 - fileState.attempt - 1} left) </button>
      {:else}
        <button onclick={requestSuggestion} disabled={busy}> Start Over </button>
      {/if}
    </div>
  {/if}

  {#if fileState.status === "renamed" && fileState.newPath}
    <div class="card-body">
      <div class="renamed-to">
        Renamed to: <code>{fileState.newPath}</code>
      </div>
    </div>
  {/if}

  {#if fileState.status === "failed" || error}
    <div class="card-body">
      <div class="err-msg">{fileState.error ?? error}</div>
      <button onclick={requestSuggestion} disabled={busy}> Retry </button>
    </div>
  {/if}
</div>

<style>
  .file-card {
    border: 2px solid var(--color-black);
    border-radius: 0;
    padding: 16px;
    background: var(--bg-card);
    box-shadow: var(--shadow-sm);
  }

  .file-card.active {
    border: 3px solid var(--color-black);
    box-shadow: var(--shadow);
    background: var(--color-white);
  }

  .file-card.busy {
    border: 3px solid var(--color-black);
    box-shadow: var(--shadow);
    opacity: 1;
  }

  .file-card.ok {
    border: 3px solid var(--color-black);
    box-shadow: var(--shadow);
    background: var(--color-tertiary);
  }

  .file-card.warn {
    border: 3px solid var(--color-black);
    box-shadow: var(--shadow);
    background: var(--color-secondary);
  }

  .file-card.err {
    border: 3px solid var(--color-black);
    box-shadow: var(--shadow);
    background: var(--color-secondary);
  }

  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .card-header-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .file-info {
    display: flex;
    gap: 12px;
    align-items: center;
    min-width: 0;
  }

  .file-icon {
    width: 44px;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--color-primary);
    border: 2px solid var(--color-black);
    font-size: 12px;
    font-weight: 700;
    color: var(--color-black);
    flex-shrink: 0;
    text-transform: uppercase;
  }

  .file-name {
    font-size: 15px;
    font-weight: 700;
    word-break: break-all;
    text-transform: uppercase;
  }

  .file-meta {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-muted);
    margin-top: 4px;
    text-transform: uppercase;
  }

  .prev-renamed {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    margin-top: 4px;
    opacity: 0.7;
    font-style: italic;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 240px;
  }

  .badge {
    font-size: 11px;
    padding: 4px 10px;
    border-radius: 0;
    font-weight: 700;
    flex-shrink: 0;
    background: var(--bg-accent);
    color: var(--color-black);
    border: 2px solid var(--color-black);
    text-transform: uppercase;
  }

  .badge.active {
    background: var(--color-primary);
    color: var(--color-black);
    border: 2px solid var(--color-black);
  }

  .badge.busy {
    background: var(--color-primary);
    color: var(--color-black);
    border: 2px solid var(--color-black);
    animation: pulse 1.5s infinite;
  }

  .badge.ok {
    background: var(--color-tertiary);
    color: var(--color-black);
    border: 2px solid var(--color-black);
  }

  .badge.warn {
    background: var(--color-secondary);
    color: var(--color-white);
    border: 2px solid var(--color-black);
  }

  .badge.err {
    background: var(--color-secondary);
    color: var(--color-white);
    border: 2px solid var(--color-black);
  }

  .card-body {
    margin-top: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .card-actions {
    display: flex;
    gap: 10px;
    margin-top: 8px;
    flex-wrap: wrap;
  }

  .suggestion {
    font-size: 14px;
    display: flex;
    gap: 8px;
    align-items: center;
    font-weight: 500;
  }

  .label {
    color: var(--text-muted);
    flex-shrink: 0;
    font-weight: 700;
    text-transform: uppercase;
  }

  code {
    background: var(--bg-accent);
    padding: 4px 10px;
    border-radius: 0;
    font-size: 13px;
    word-break: break-all;
    border: 2px solid var(--color-black);
    font-weight: 700;
  }

  .attempt-info {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  button {
    padding: 8px 14px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    background: var(--bg-input);
    color: var(--text);
    font-size: 12px;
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

  button.accept {
    background: var(--color-tertiary);
    border: 2px solid var(--color-black);
    color: var(--color-black);
  }

  button.accept:hover {
    background: var(--color-tertiary);
    opacity: 1;
  }

  button.reject {
    background: var(--color-secondary);
    border: 2px solid var(--color-black);
    color: var(--color-white);
  }

  button.reject:hover {
    background: var(--color-secondary);
    opacity: 1;
  }

  .muted {
    font-size: 14px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .renamed-to {
    font-size: 14px;
    font-weight: 700;
  }

  .err-msg {
    font-size: 13px;
    font-weight: 700;
    color: var(--color-white);
    padding: 10px 12px;
    background: var(--color-secondary);
    border: 2px solid var(--color-black);
    box-shadow: var(--shadow-sm);
  }

  .spinner {
    width: 20px;
    height: 20px;
    border: 3px solid var(--color-black);
    border-top-color: var(--color-primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes pulse { 0%, 100% { opacity: 1; } 50% { opacity: 0.6; } }

  .remove-btn {
    width: 28px;
    height: 28px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--color-black);
    border-radius: 0;
    background: var(--bg-input);
    color: var(--color-black);
    font-size: 18px;
    font-weight: 700;
    cursor: pointer;
    font-family: inherit;
    line-height: 1;
    box-shadow: var(--shadow-sm);
  }

  .remove-btn:hover {
    background: var(--color-secondary);
    color: var(--color-white);
    box-shadow: var(--shadow-pressed);
    transform: translate(1px, 1px);
  }
</style>
