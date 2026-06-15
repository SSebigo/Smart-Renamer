<script lang="ts">
  import { onMount } from "svelte";
  import Settings from "$lib/components/Settings.svelte";
  import FileList from "$lib/components/FileList.svelte";
  import SortPanel from "$lib/components/SortPanel.svelte";
  import StatusBar from "$lib/components/StatusBar.svelte";
  import { loadHistory } from "$lib/stores/renameHistory";

  let tab = $state<"rename" | "sort">("rename");

  onMount(() => {
    loadHistory();
  });
</script>

<div class="app">
  <aside class="sidebar">
    <div class="brand">
      <h1>Smart Renamer</h1>
      <span class="subtitle">Rename files with local AI</span>
    </div>
    <Settings />
  </aside>
  <main class="main">
    <div class="tab-bar">
      <button
        class="tab"
        class:active={tab === "rename"}
        onclick={() => (tab = "rename")}
      > Rename </button>
      <button
        class="tab"
        class:active={tab === "sort"}
        onclick={() => (tab = "sort")}
      > Sort </button>
    </div>
    {#if tab === "rename"}
      <FileList />
      <StatusBar />
    {:else}
      <SortPanel />
    {/if}
  </main>
</div>

<style>
  :global(*) {
    margin: 0;
    padding: 0;
    box-sizing: border-box;
  }

  :global(:root) {
    --color-primary: #FFDE00;
    --color-secondary: #FF006E;
    --color-tertiary: #00F5FF;
    --color-black: #000000;
    --color-white: #FFFFFF;

    --bg: var(--color-white);
    --bg-card: var(--color-white);
    --bg-input: #F0F0F0;
    --bg-accent: #E8E8E8;
    --border: var(--color-black);
    --text: var(--color-black);
    --text-muted: #333333;
    --accent: var(--color-primary);
    --accent-hover: var(--color-primary);

    --shadow: 4px 4px 0 0 var(--color-black);
    --shadow-sm: 2px 2px 0 0 var(--color-black);
    --shadow-pressed: 1px 1px 0 0 var(--color-black);

    font-family: 'Space Grotesk', -apple-system, BlinkMacSystemFont, sans-serif;
    font-size: 14px;
    color: var(--text);
    background: var(--bg);
  }

  .app {
    display: flex;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
  }

  .sidebar {
    width: 300px;
    min-width: 300px;
    background: var(--bg-card);
    border-right: 3px solid var(--color-black);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  .brand {
    padding: 20px 16px 12px;
  }

  .brand h1 {
    font-size: 24px;
    font-weight: 700;
    color: var(--text);
    text-transform: uppercase;
    letter-spacing: -0.5px;
    line-height: 1.1;
  }

  .subtitle {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-muted);
    margin-top: 4px;
    text-transform: uppercase;
    letter-spacing: 0.3px;
  }

  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 24px;
    min-height: 0;
    overflow: hidden;
  }

  .tab-bar {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
    border-bottom: 3px solid var(--color-black);
    padding-bottom: 10px;
    flex-shrink: 0;
  }

  .tab {
    padding: 10px 24px;
    border: 2px solid var(--color-black);
    background: var(--color-white);
    color: var(--text-muted);
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    font-family: inherit;
    text-transform: uppercase;
    box-shadow: var(--shadow-sm);
  }

  .tab:hover {
    background: var(--bg-accent);
    color: var(--text);
  }

  .tab.active {
    background: var(--color-primary);
    color: var(--color-black);
    border: 2px solid var(--color-black);
    box-shadow: var(--shadow);
  }
</style>
