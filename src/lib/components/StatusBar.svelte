<script lang="ts">
  import { isConfigured } from "$lib/stores/settings";
  import type { SessionInfo } from "$lib/types";

  let sessions = $state<SessionInfo[]>([]);
  let interval: ReturnType<typeof setInterval> | null = null;

  $effect(() => {
    interval = setInterval(async () => {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const status = await invoke<SessionInfo[]>("get_session_status");
        sessions = status;
      } catch {}
    }, 2000);

    return () => {
      if (interval) clearInterval(interval);
    };
  });
</script>

<div class="status-bar">
  <div class="status-item" class:configured={$isConfigured}>
    <span class="dot" class:ok={$isConfigured}></span>
    {$isConfigured ? "LLM Configured" : "LLM Not Configured"}
  </div>

  {#if sessions.length > 0}
    <div class="sessions">
      {#each sessions as session}
        <div class="session-bar">
          <span class="session-label">{session.id.replace("session-", "S")}</span>
          <div class="bar-track">
            <div
              class="bar-fill"
              class:warn={session.token_percent >= 0.5}
              class:danger={session.token_percent >= 0.75}
              style="width: {Math.min(session.token_percent * 100, 100)}%"
            ></div>
          </div>
          <span class="session-pct">{Math.round(session.token_percent * 100)}%</span>
        </div>
      {/each}
    </div>
  {:else}
    <span class="muted">No active sessions</span>
  {/if}
</div>

<style>
  .status-bar {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 10px 20px;
    background: var(--bg-card);
    border-top: 3px solid var(--color-black);
    font-size: 12px;
    flex-shrink: 0;
    font-weight: 700;
    text-transform: uppercase;
  }

  .status-item {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text);
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 0;
    background: var(--color-secondary);
    border: 2px solid var(--color-black);
  }

  .dot.ok {
    background: var(--color-tertiary);
  }

  .sessions {
    display: flex;
    gap: 16px;
    margin-left: auto;
  }

  .session-bar {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .session-label {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
  }

  .bar-track {
    width: 80px;
    height: 10px;
    background: var(--bg-accent);
    border: 2px solid var(--color-black);
    border-radius: 0;
    overflow: hidden;
  }

  .bar-fill {
    height: 100%;
    background: var(--color-tertiary);
    border-radius: 0;
    transition: width 0.3s, background 0.3s;
  }

  .bar-fill.warn {
    background: var(--color-primary);
  }

  .bar-fill.danger {
    background: var(--color-secondary);
  }

  .session-pct {
    font-size: 11px;
    font-weight: 700;
    color: var(--text);
    width: 32px;
  }

  .muted {
    color: var(--text-muted);
    margin-left: auto;
    font-weight: 700;
  }
</style>
