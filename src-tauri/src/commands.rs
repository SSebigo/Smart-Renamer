use crate::config::{FileInfo, LlmConfig, RenameEntry, SessionInfo, SortEntry};
use crate::files::metadata::{extract_file_info, extract_metadata};
use crate::llm::session::SessionPool;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use tauri::{Emitter, State};
use tokio::sync::Mutex;

pub struct AppState {
    pub pool: Arc<Mutex<SessionPool>>,
    pub config: Arc<Mutex<LlmConfig>>,
    pub client: reqwest::Client,
}

#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> Result<LlmConfig, String> {
    let config = state.config.lock().await;
    Ok(config.clone())
}

#[tauri::command]
pub async fn save_config(
    state: State<'_, AppState>,
    config: LlmConfig,
) -> Result<(), String> {
    config.save()?;

    let mut current = state.config.lock().await;
    *current = config.clone();

    let mut pool = state.pool.lock().await;
    *pool = SessionPool::new(config);

    Ok(())
}

#[tauri::command]
pub async fn test_connection(config: LlmConfig) -> Result<String, String> {
    if config.server_url.is_empty() {
        return Err("Server URL is empty".to_string());
    }
    if config.model_name.is_empty() {
        return Err("Model name is empty".to_string());
    }

    let client = reqwest::Client::new();
    let url = if config.server_url.ends_with('/') {
        format!("{}models", config.server_url)
    } else {
        format!("{}/models", config.server_url)
    };

    let response = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Connection failed: {}", e))?;

    if response.status().is_success() {
        let body: serde_json::Value = response.json().await.unwrap_or_default();
        Ok(format!(
            "Connected. Available models: {}",
            serde_json::to_string_pretty(&body).unwrap_or_default()
        ))
    } else {
        Err(format!("Server returned: {}", response.status()))
    }
}

#[tauri::command]
pub async fn analyze_files(paths: Vec<String>) -> Result<Vec<FileInfo>, String> {
    let mut results = Vec::new();
    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.exists() {
            return Err(format!("File not found: {}", path_str));
        }
        let info = extract_metadata(path)?;
        results.push(info);
    }
    Ok(results)
}

#[tauri::command]
pub async fn suggest_name(
    state: State<'_, AppState>,
    file_path: String,
    attempt: u32,
    previous_suggestion: Option<String>,
) -> Result<String, String> {
    if attempt >= 3 {
        return Err("Max retry attempts reached".to_string());
    }

    let path = Path::new(&file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }

    let file = extract_file_info(path)?;

    let config = state.config.lock().await;
    let pool = state.pool.clone();
    let client = state.client.clone();
    drop(config);

    let (session_idx, conn_arc) = {
        let mut pool_guard = pool.lock().await;
        pool_guard.acquire().await
    };

    let mut conn = conn_arc.lock().await;

    let result = if attempt == 0 {
        let size = crate::config::format_size(file.size);
        let message = conn.user_message_for_file(
            &file.name,
            &file.extension,
            &size,
            &file.created,
            &file.modified,
            &file.content_preview,
            file.pdf_metadata
                .as_ref()
                .and_then(|m| m.title.as_deref()),
            file.pdf_metadata
                .as_ref()
                .and_then(|m| m.author.as_deref()),
            file.pdf_metadata.as_ref().and_then(|m| m.page_count),
        );
        conn.suggest_name(&message, attempt == 0, &client).await
    } else {
        let prev = previous_suggestion.unwrap_or_default();
        let message = conn.retry_message(&prev);
        conn.suggest_name(&message, false, &client).await
    };

    drop(conn);

    {
        let mut pool_guard = pool.lock().await;
        pool_guard.return_session(session_idx).await;
    }

    result
}

#[tauri::command]
pub async fn rename_file(file_path: String, new_name: String, naming_scheme: String) -> Result<String, String> {
    let old_path = Path::new(&file_path);

    if !old_path.exists() {
        return Err(format!("File not found: {}", file_path));
    }

    let parent = old_path
        .parent()
        .ok_or_else(|| "Cannot determine parent directory".to_string())?;

    let extension = old_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let new_filename = if extension.is_empty() {
        new_name.clone()
    } else {
        format!("{}.{}", new_name, extension)
    };

    let new_path = parent.join(&new_filename);

    if new_path.exists() {
        return Err(format!("A file named '{}' already exists", new_filename));
    }

    std::fs::rename(old_path, &new_path)
        .map_err(|e| format!("Failed to rename: {}", e))?;

    let new_path_str = new_path.to_string_lossy().to_string();
    let _ = crate::files::db::add(&file_path, &new_path_str, &naming_scheme);

    Ok(new_path_str)
}

#[derive(Clone, Serialize)]
struct ScanProgress {
    count: u32,
    path: String,
}

#[tauri::command]
pub async fn scan_folder(
    app_handle: tauri::AppHandle,
    folder_path: String,
    extensions: Vec<String>,
) -> Result<Vec<FileInfo>, String> {
    let dir = Path::new(&folder_path);
    if !dir.is_dir() {
        return Err(format!("Not a directory: {}", folder_path));
    }

    let mut results = Vec::new();
    let mut count: u32 = 0;
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Error reading entry: {}", e))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if extensions.iter().any(|e| e.to_lowercase() == ext) {
            count += 1;
            let _ = app_handle.emit(
                "scan-progress",
                ScanProgress {
                    count,
                    path: path.to_string_lossy().to_string(),
                },
            );

            match extract_metadata(&path) {
                Ok(info) => results.push(info),
                Err(e) => eprintln!("Skipping {}: {}", path.display(), e),
            }
        }
    }

    Ok(results)
}

#[tauri::command]
pub async fn get_session_status(
    state: State<'_, AppState>,
) -> Result<Vec<SessionInfo>, String> {
    let pool = state.pool.lock().await;
    Ok(pool.status().await)
}

#[tauri::command]
pub async fn get_rename_history() -> Result<Vec<RenameEntry>, String> {
    Ok(crate::files::db::load_all())
}

#[tauri::command]
pub async fn clear_rename_history() -> Result<(), String> {
    crate::files::db::clear_all()
}

const SORT_SYSTEM_PROMPT: &str = r#"You are a file organization assistant. Given a list of files with their metadata and content previews, suggest how to organize them into folders.

Respond with ONLY a JSON object, no other text. The JSON must have an "assignments" array. Each element has:
- "file": the original file path (exactly as provided)
- "folder": the target folder path (may include subfolders with /, e.g. "finance/invoices", lowercase with underscores)
- "reason": brief explanation (max 60 chars)

Rules:
1. Group files by subject matter or purpose
2. Use short, descriptive folder paths (nested subfolders allowed, e.g. "work/projects")
3. Files with similar content go in the same folder
4. If given existing folders, only use those folder names
5. If suggesting new folders, create a logical categorization with subfolders as needed
6. Every file must be assigned to exactly one folder"#;

#[tauri::command]
pub async fn list_subfolders(folder_path: String) -> Result<Vec<String>, String> {
    let dir = Path::new(&folder_path);
    if !dir.is_dir() {
        return Err(format!("Not a directory: {}", folder_path));
    }

    let mut folders = Vec::new();
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Error reading entry: {}", e))?;
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(name) = entry.file_name().to_str() {
                folders.push(name.to_string());
            }
        }
    }

    folders.sort();
    Ok(folders)
}

#[tauri::command]
pub async fn sort_files(
    state: State<'_, AppState>,
    source_folder: String,
    mode: String,
    existing_folders: Vec<String>,
    extensions: Vec<String>,
) -> Result<Vec<SortEntry>, String> {
    let dir = Path::new(&source_folder);
    if !dir.is_dir() {
        return Err(format!("Not a directory: {}", source_folder));
    }

    let mut files: Vec<FileInfo> = Vec::new();
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Error reading entry: {}", e))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if extensions.iter().any(|e| e.to_lowercase() == ext) {
            match extract_file_info(&path) {
                Ok(info) => files.push(info),
                Err(e) => eprintln!("Skipping {}: {}", path.display(), e),
            }
        }
    }

    if files.is_empty() {
        return Err("No matching files found".to_string());
    }

    let mut prompt = String::from("Source folder: ");
    prompt.push_str(&source_folder);
    prompt.push('\n');

    if mode == "existing" && !existing_folders.is_empty() {
        prompt.push_str("Use only these existing subfolders:\n");
        for f in &existing_folders {
            prompt.push_str(&format!("  - {}\n", f));
        }
        prompt.push('\n');
    } else {
        prompt.push_str("Suggest new folders and subfolders based on content patterns (e.g. \"finance/invoices\").\n\n");
    }

    prompt.push_str("Files to organize:\n\n");
    for (i, f) in files.iter().enumerate() {
        let size = crate::config::format_size(f.size);
        prompt.push_str(&format!("--- File {} ---\n", i + 1));
        prompt.push_str(&format!("Path: {}\n", f.path));
        prompt.push_str(&format!("Name: {}.{}\n", f.name, f.extension));
        prompt.push_str(&format!("Size: {}\n", size));
        prompt.push_str(&format!("Modified: {}\n", f.modified));
        if let Some(ref meta) = f.pdf_metadata {
            if let Some(ref title) = meta.title {
                prompt.push_str(&format!("PDF Title: {}\n", title));
            }
            if let Some(ref author) = meta.author {
                prompt.push_str(&format!("PDF Author: {}\n", author));
            }
            if let Some(pages) = meta.page_count {
                prompt.push_str(&format!("Pages: {}\n", pages));
            }
        }
        if !f.content_preview.is_empty() {
            let preview = truncate_for_prompt(&f.content_preview, 2000);
            prompt.push_str(&format!("Content: {}\n", preview));
        }
        prompt.push('\n');
    }

    prompt.push_str("\nRespond with the JSON assignments now.");

    let config = state.config.lock().await;

    let model_name = config.model_name.clone();
    let server_url = config.server_url.clone();
    let temperature = config.temperature;
    drop(config);

    let response = {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(600))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;
        let url = if server_url.ends_with("/chat/completions") {
            server_url.clone()
        } else if server_url.ends_with('/') {
            format!("{}chat/completions", server_url)
        } else {
            format!("{}/chat/completions", server_url)
        };

        let body = serde_json::json!({
            "model": model_name,
            "messages": [
                {"role": "system", "content": SORT_SYSTEM_PROMPT},
                {"role": "user", "content": prompt}
            ],
            "temperature": temperature,
            "stream": false,
        });

        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("LLM server returned {}: {}", status, body));
        }

        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse sort response: {}", e))?;
        body["choices"][0]["message"]["content"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "Response missing content field".to_string())?
    };

    parse_sort_response(&response)
}

fn truncate_for_prompt(text: &str, max_chars: usize) -> String {
    if text.len() <= max_chars {
        text.to_string()
    } else {
        let truncated = &text[..max_chars];
        if let Some(last_space) = truncated.rfind(' ') {
            format!("{}...", &truncated[..last_space])
        } else {
            format!("{}...", truncated)
        }
    }
}

fn parse_sort_response(response: &str) -> Result<Vec<SortEntry>, String> {
    let json_text = extract_json(response);

    let parsed: serde_json::Value = serde_json::from_str(&json_text)
        .map_err(|e| format!("Failed to parse LLM response as JSON: {}\n\nResponse was: {}", e, response))?;

    let assignments = parsed["assignments"]
        .as_array()
        .ok_or_else(|| format!("Response missing 'assignments' array. Response: {}", response))?;

    let mut entries = Vec::new();
    for item in assignments {
        let file_path = item["file"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let target_folder = item["folder"]
            .as_str()
            .unwrap_or("unsorted")
            .to_string();
        let reason = item["reason"]
            .as_str()
            .unwrap_or("")
            .to_string();

        if file_path.is_empty() {
            continue;
        }

        entries.push(SortEntry {
            file_path,
            target_folder,
            reason,
        });
    }

    if entries.is_empty() {
        return Err("No assignments found in response".to_string());
    }

    Ok(entries)
}

fn extract_json(text: &str) -> String {
    if let Some(start) = text.find("```json") {
        if let Some(end) = text[start + 7..].find("```") {
            return text[start + 7..start + 7 + end].trim().to_string();
        }
    }
    if let Some(start) = text.find("```") {
        if let Some(end) = text[start + 3..].find("```") {
            return text[start + 3..start + 3 + end].trim().to_string();
        }
    }
    if let Some(start) = text.find('{') {
        let mut depth = 0;
        let mut end = start;
        for (i, ch) in text[start..].char_indices() {
            if ch == '{' { depth += 1; }
            if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    end = start + i + 1;
                    break;
                }
            }
        }
        return text[start..end].to_string();
    }
    text.to_string()
}

#[tauri::command]
pub async fn execute_sort(entries: Vec<SortEntry>) -> Result<Vec<SortEntry>, String> {
    let mut results = Vec::new();

    for entry in entries {
        let old_path = Path::new(&entry.file_path);
        if !old_path.exists() {
            results.push(SortEntry {
                reason: format!("File not found: {}", entry.file_path),
                ..entry
            });
            continue;
        }

        let parent = old_path
            .parent()
            .ok_or_else(|| "Cannot determine parent directory".to_string())?;

        let target_dir = parent.join(&entry.target_folder);
        std::fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Failed to create folder {}: {}", target_dir.display(), e))?;

        let filename = old_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");
        let new_path = target_dir.join(filename);

        if new_path.exists() {
            results.push(SortEntry {
                reason: format!("Target already exists: {}", new_path.display()),
                ..entry
            });
            continue;
        }

        std::fs::rename(old_path, &new_path)
            .map_err(|e| format!("Failed to move: {}", e))?;

        let _ = crate::files::db::add(
            &entry.file_path,
            &new_path.to_string_lossy(),
            "",
        );

        results.push(SortEntry {
            reason: format!("Moved to {}", new_path.display()),
            ..entry
        });
    }

    Ok(results)
}
