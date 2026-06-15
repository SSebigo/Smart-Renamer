use crate::config::{format_size, format_timestamp, FileInfo};
use chrono::{DateTime, Utc};
use std::fs;
use std::path::Path;

pub fn extract_metadata(path: &Path) -> Result<FileInfo, String> {
    let metadata =
        fs::metadata(path).map_err(|e| format!("Failed to read file metadata: {}", e))?;

    let name = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();
    let size = metadata.len();

    let created = metadata
        .created()
        .ok()
        .map(|t| {
            let dt: DateTime<Utc> = t.into();
            format_timestamp(dt)
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let modified = metadata
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Utc> = t.into();
            format_timestamp(dt)
        })
        .unwrap_or_else(|| "Unknown".to_string());

    Ok(FileInfo {
        path: path.to_string_lossy().to_string(),
        name,
        extension,
        size,
        created,
        modified,
        content_preview: String::new(),
        pdf_metadata: None,
    })
}

pub fn extract_file_info(path: &Path) -> Result<FileInfo, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let mut info = extract_metadata(path)?;

    match ext.as_str() {
        "pdf" => {
            let (content, pdf_meta) = super::pdf::extract_pdf_info(path)?;
            info.content_preview = content;
            info.pdf_metadata = Some(pdf_meta);
        }
        _ => {
            info.content_preview = format!(
                "File type not yet supported for content preview. Size: {}",
                format_size(info.size)
            );
        }
    }

    Ok(info)
}
