mod commands;
mod config;
mod files;
mod llm;

use commands::AppState;
use config::LlmConfig;
use llm::session::SessionPool;
use std::sync::Arc;
use tokio::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crate::files::db::init();

    let config = LlmConfig::load();
    let pool = SessionPool::new(config.clone());

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(120))
        .pool_max_idle_per_host(4)
        .build()
        .expect("Failed to build HTTP client");

    let state = AppState {
        pool: Arc::new(Mutex::new(pool)),
        config: Arc::new(Mutex::new(config)),
        client,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::test_connection,
            commands::analyze_files,
            commands::scan_folder,
            commands::suggest_name,
            commands::rename_file,
            commands::get_session_status,
            commands::get_rename_history,
            commands::clear_rename_history,
            commands::sort_files,
            commands::list_subfolders,
            commands::execute_sort,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}