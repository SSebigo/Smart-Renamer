use crate::config::PdfMetadata;
use std::path::Path;

pub fn extract_pdf_info(path: &Path) -> Result<(String, PdfMetadata), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read PDF: {}", e))?;

    let text_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(&bytes)
    }));

    let text = match text_result {
        Ok(Ok(t)) => t,
        _ => String::from("(content unavailable - unsupported PDF encoding)"),
    };

    let content_preview = truncate_text(&text, 3000);

    let page_count = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(&bytes).ok()
    }))
    .ok()
    .flatten()
    .map(|_| estimate_page_count(&bytes));

    let pdf_meta = PdfMetadata {
        title: extract_pdf_title(&bytes),
        author: None,
        page_count,
    };

    Ok((content_preview, pdf_meta))
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut end = 0;
    let mut count = 0;
    for (i, _) in text.char_indices() {
        if count >= max_chars {
            break;
        }
        end = i;
        count += 1;
    }
    if end == 0 || count <= max_chars {
        return text.to_string();
    }
    let safe = &text[..end];
    if let Some(last_space) = safe.rfind(' ') {
        format!("{}...", &safe[..last_space])
    } else {
        format!("{}...", safe)
    }
}

fn extract_pdf_title(bytes: &[u8]) -> Option<String> {
    let patterns: &[&[u8]] = &[b"/Title (", b"/Title<", b"/Title["];

    for pattern in patterns {
        let pos = find_bytes(bytes, pattern)?;
        let start = pos + pattern.len();

        let end_byte = if pattern.ends_with(b"(") {
            b')'
        } else if pattern.ends_with(b"<") {
            b'>'
        } else {
            b']'
        };

        let mut depth: u32 = 0;
        let mut end = start;
        for &b in &bytes[start..] {
            if b == pattern[pattern.len() - 1] {
                depth += 1;
            }
            if b == end_byte {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            end += 1;
            if end >= bytes.len() {
                return None;
            }
        }

        if end <= start {
            continue;
        }

        let raw = &bytes[start..end];
        let decoded = decode_pdf_bytes(raw);
        if !decoded.is_empty() {
            return Some(decoded);
        }
    }

    None
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

fn decode_pdf_bytes(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    text.replace("\\(", "(")
        .replace("\\)", ")")
        .replace("\\n", "\n")
        .replace("\\r", "\r")
        .replace("\\t", "\t")
        .to_string()
}

fn estimate_page_count(bytes: &[u8]) -> u32 {
    let mut count = 0u32;
    let mut pos = 0;

    while let Some(found) = find_bytes(&bytes[pos..], b"/Type") {
        let idx = pos + found;
        if idx + 6 >= bytes.len() {
            break;
        }
        let region = &bytes[idx..(idx + 30).min(bytes.len())];
        if let Some(page_pos) = find_bytes(region, b"/Page") {
            let between = &region[..page_pos];
            if !find_bytes(between, b"/").is_some() {
                count += 1;
            }
        }
        pos = idx + 5;
    }

    count.max(1)
}
