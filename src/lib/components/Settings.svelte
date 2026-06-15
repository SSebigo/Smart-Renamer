<script lang="ts">
  import { settings, saveConfig, loadConfig } from "$lib/stores/settings";
  import { clearHistory } from "$lib/stores/renameHistory";
  import { invoke } from "@tauri-apps/api/core";
  import type { LlmConfig } from "$lib/types";

  let local = $state<LlmConfig>({
    server_url: "",
    model_name: "",
    max_parallel: 2,
    context_threshold: 0.6,
    max_context_tokens: 4096,
    temperature: 0.7,
    naming_scheme: "snake_case",
  });
  let connectionStatus = $state("");
  let connectionError = $state("");
  let testing = $state(false);
  let loading = $state(true);

  $effect(() => {
    loadConfig().then((config) => {
      local = { ...config };
      loading = false;
    });
  });

  async function testConnection() {
    testing = true;
    connectionStatus = "";
    connectionError = "";
    try {
      const result = await invoke<string>("test_connection", { config: local });
      connectionStatus = result;
    } catch (e) {
      connectionError = String(e);
    }
    testing = false;
  }

  async function handleSave() {
    try {
      await saveConfig(local);
    } catch (e) {
      connectionError = String(e);
    }
  }

  async function handleClearHistory() {
    await clearHistory();
  }
</script>

<div class="settings-panel">
  <h2>LLM Settings</h2>

  {#if loading}
    <p class="muted">Loading...</p>
  {:else}
    <label>
      <span>Server URL</span>
      <input
        type="text"
        bind:value={local.server_url}
        placeholder="http://localhost:1234/v1"
      />
    </label>

    <label>
      <span>Model Name</span>
      <input
        type="text"
        bind:value={local.model_name}
        placeholder="llama-3-8b-instruct"
      />
    </label>

    <label>
      <span>Max Parallel Sessions</span>
      <input
        type="number"
        bind:value={local.max_parallel}
        min={1}
        max={8}
      />
    </label>

    <label>
      <span>Context Threshold ({Math.round(local.context_threshold * 100)}%)</span>
      <input
        type="range"
        bind:value={local.context_threshold}
        min={0.3}
        max={0.9}
        step={0.05}
      />
    </label>

    <label>
      <span>Max Context Tokens ({local.max_context_tokens})</span>
      <select bind:value={local.max_context_tokens}>
        <option value={2048}>2048</option>
        <option value={4096}>4096</option>
        <option value={8192}>8192</option>
        <option value={16384}>16384</option>
        <option value={32768}>32768</option>
        <option value={65536}>65536</option>
        <option value={131072}>131072</option>
      </select>
    </label>

    <label>
      <span>Naming Scheme</span>
      <select bind:value={local.naming_scheme}>
        <option value="snake_case">snake_case</option>
        <option value="camelCase">camelCase</option>
        <option value="PascalCase">PascalCase</option>
        <option value="kebab-case">kebab-case</option>
      </select>
    </label>

    <div class="button-row">
      <button onclick={handleSave}> Save Config </button>
      <button onclick={testConnection} disabled={testing || !local.server_url || !local.model_name}>
        {testing ? "Testing..." : "Test Connection"}
      </button>
    </div>

    <div class="danger-section">
      <button class="danger-btn" onclick={handleClearHistory}> Clear Rename History </button>
    </div>

    {#if connectionStatus}
      <div class="status ok">{connectionStatus}</div>
    {/if}
    {#if connectionError}
      <div class="status error">{connectionError}</div>
    {/if}
  {/if}
</div>

<style>
  .settings-panel {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  h2 {
    margin: 0 0 8px 0;
    font-size: 18px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
    color: var(--text);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.3px;
  }

  label span {
    font-weight: 700;
  }

  input, select {
    padding: 10px 12px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    font-size: 13px;
    background: var(--bg-input);
    color: var(--text);
    outline: none;
    font-family: 'Space Grotesk', sans-serif;
    box-shadow: var(--shadow-sm);
  }

  input:focus, select:focus {
    background: var(--color-white);
    box-shadow: var(--shadow);
  }

  select {
    cursor: pointer;
  }

  .button-row {
    display: flex;
    gap: 8px;
  }

  button {
    padding: 10px 18px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    background: var(--color-primary);
    color: var(--color-black);
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    font-family: inherit;
    text-transform: uppercase;
    box-shadow: var(--shadow-sm);
  }

  button:hover {
    box-shadow: var(--shadow-pressed);
    transform: translate(1px, 1px);
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
    box-shadow: none;
    transform: none;
  }

  .status {
    padding: 10px 12px;
    border-radius: 0;
    font-size: 12px;
    font-weight: 700;
    word-break: break-all;
    border: 2px solid var(--color-black);
    box-shadow: var(--shadow-sm);
  }

  .ok {
    background: var(--color-tertiary);
    color: var(--color-black);
  }

  .error {
    background: var(--color-secondary);
    color: var(--color-white);
  }

  .muted {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .danger-section {
    margin-top: 16px;
  }

  .danger-btn {
    padding: 10px 18px;
    border: 2px solid var(--color-black);
    border-radius: 0;
    background: var(--color-white);
    color: var(--color-secondary);
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    font-family: inherit;
    text-transform: uppercase;
    box-shadow: var(--shadow-sm);
  }

  .danger-btn:hover {
    background: var(--color-secondary);
    color: var(--color-white);
    box-shadow: var(--shadow-pressed);
    transform: translate(1px, 1px);
  }
</style>
