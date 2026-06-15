import { writable, derived } from "svelte/store";
import type { LlmConfig } from "$lib/types";

export const defaultConfig: LlmConfig = {
  server_url: "http://localhost:1234/v1",
  model_name: "",
  max_parallel: 2,
  context_threshold: 0.6,
  max_context_tokens: 4096,
  temperature: 0.7,
  naming_scheme: "snake_case",
};

export const settings = writable<LlmConfig>(defaultConfig);

export const isConfigured = derived(settings, ($s) => {
  return $s.server_url.length > 0 && $s.model_name.length > 0;
});

export async function loadConfig(): Promise<LlmConfig> {
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const config = await invoke<LlmConfig>("get_config");
    settings.set(config);
    return config;
  } catch {
    return defaultConfig;
  }
}

export async function saveConfig(config: LlmConfig): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("save_config", { config });
  settings.set(config);
}
