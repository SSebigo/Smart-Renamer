use crate::config::LlmConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    stream: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: String,
}

#[derive(Debug, Deserialize)]
struct Usage {
    total_tokens: u32,
}

const SYSTEM_PROMPT_BASE: &str = r#"You are a file naming assistant. Your task is to suggest a concise, descriptive filename based on the file's content, metadata, and current name.

Rules:
1. Keep the suggested filename under 100 characters
"#;

const SYSTEM_PROMPT_TAIL: &str = r#"3. Include the most relevant keywords from the file content
4. Focus on making the name descriptive so someone can understand what the file contains
5. Do NOT include a file extension in your response
6. Reply with ONLY the suggested filename, nothing else. No quotes, no explanation."#;

fn system_prompt(scheme: &str) -> String {
    let rule2 = match scheme {
        "camelCase" => "2. Use camelCase format (first word lowercase, subsequent words capitalized, no separators, e.g. myFileName)",
        "PascalCase" => "2. Use PascalCase format (every word capitalized, no separators, e.g. MyFileName)",
        "kebab-case" => "2. Use kebab-case format (lowercase words separated by hyphens, e.g. my-file-name)",
        _ => "2. Use snake_case format (lowercase words separated by underscores, e.g. my_file_name)",
    };
    format!("{}\n{}\n{}", SYSTEM_PROMPT_BASE, rule2, SYSTEM_PROMPT_TAIL)
}

#[derive(Debug, Clone, Serialize)]
pub struct LlmConnection {
    config: LlmConfig,
    conversation: Vec<Message>,
    estimated_tokens: u32,
    id: String,
    files_processed: u32,
}

impl LlmConnection {
    pub fn new(config: LlmConfig, id: String) -> Self {
        let prompt = system_prompt(&config.naming_scheme);
        let system_msg = Message {
            role: "system".to_string(),
            content: prompt,
        };
        let tokens = crate::config::estimate_tokens(&system_msg.content);

        Self {
            config,
            conversation: vec![system_msg],
            estimated_tokens: tokens,
            id,
            files_processed: 0,
        }
    }

    #[allow(dead_code)]
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn token_usage(&self) -> u32 {
        self.estimated_tokens
    }

    pub fn token_percent(&self) -> f32 {
        if self.config.max_context_tokens == 0 {
            return 0.0;
        }
        self.estimated_tokens as f32 / self.config.max_context_tokens as f32
    }

    pub fn is_near_limit(&self) -> bool {
        self.token_percent() >= self.config.context_threshold
    }

    pub fn files_processed(&self) -> u32 {
        self.files_processed
    }

    #[allow(dead_code)]
    pub fn can_handle(&self, additional_tokens: u32) -> bool {
        let total = self.estimated_tokens + additional_tokens;
        total < ((self.config.max_context_tokens as f32 * 0.9) as u32)
    }

    pub fn add_message(&mut self, role: &str, content: &str) {
        self.conversation.push(Message {
            role: role.to_string(),
            content: content.to_string(),
        });
    }

    #[allow(dead_code)]
    pub fn clear_conversation(&mut self) {
        let system_msg = self.conversation.first().cloned();
        self.estimated_tokens = 0;
        self.conversation.clear();
        if let Some(msg) = system_msg {
            self.estimated_tokens = crate::config::estimate_tokens(&msg.content);
            self.conversation.push(msg);
        }
    }

    pub fn user_message_for_file(
        &self,
        name: &str,
        extension: &str,
        size: &str,
        created: &str,
        modified: &str,
        content_preview: &str,
        pdf_title: Option<&str>,
        pdf_author: Option<&str>,
        pdf_pages: Option<u32>,
    ) -> String {
        let mut msg = format!(
            "Current filename: {}\nFile extension: {}\nSize: {}\nCreated: {}\nModified: {}",
            name, extension, size, created, modified
        );

        if let Some(title) = pdf_title {
            msg.push_str(&format!("\nPDF Title: {}", title));
        }
        if let Some(author) = pdf_author {
            msg.push_str(&format!("\nPDF Author: {}", author));
        }
        if let Some(pages) = pdf_pages {
            msg.push_str(&format!("\nPages: {}", pages));
        }

        msg.push_str(&format!("\n\nContent preview:\n{}", content_preview));

        msg
    }

    pub fn retry_message(&self, previous_suggestion: &str) -> String {
        format!(
            "The suggested name \"{}\" was rejected. Please propose a different, better name following the same rules. Reply with ONLY the new suggested filename.",
            previous_suggestion
        )
    }

    pub async fn suggest_name(&mut self, user_message: &str, clear_first: bool, client: &reqwest::Client) -> Result<String, String> {
        if clear_first {
            self.clear_conversation();
        }

        self.add_message("user", user_message);

        let url = if self.config.server_url.ends_with("/chat/completions") {
            self.config.server_url.clone()
        } else if self.config.server_url.ends_with('/') {
            format!("{}chat/completions", self.config.server_url)
        } else {
            format!("{}/chat/completions", self.config.server_url)
        };

        let request = ChatRequest {
            model: self.config.model_name.clone(),
            messages: self.conversation.clone(),
            temperature: self.config.temperature,
            stream: false,
        };

        let response = client
            .post(&url)
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("LLM server returned {}: {}", status, body));
        }

        let chat_response: ChatResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse response: {}", e))?;

        if let Some(usage) = chat_response.usage {
            self.estimated_tokens = usage.total_tokens;
        }

        let suggestion = chat_response
            .choices
            .first()
            .ok_or_else(|| "No response from LLM".to_string())?
            .message
            .content
            .trim()
            .to_string();

        let cleaned = clean_suggestion(&suggestion, &self.config.naming_scheme);
        self.add_message("assistant", &cleaned);
        self.files_processed += 1;

        Ok(cleaned)
    }
}

fn clean_suggestion(s: &str, scheme: &str) -> String {
    let s = s.trim();
    let s = s.trim_matches('"').trim_matches('\'');

    let words: Vec<&str> = s
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| c == '.' || c == ',' || c == ';' || c == '(' || c == ')' || c == '[' || c == ']'))
        .filter(|w| !w.is_empty())
        .collect();

    let joined = match scheme {
        "camelCase" => {
            let mut s = String::new();
            for (i, w) in words.iter().enumerate() {
                if i == 0 {
                    s.push_str(&w.to_lowercase());
                } else {
                    let mut c = w.chars();
                    match c.next() {
                        Some(ch) => {
                            s.push(ch.to_uppercase().next().unwrap_or(ch));
                            s.push_str(&c.as_str().to_lowercase());
                        }
                        None => {}
                    }
                }
            }
            s
        }
        "PascalCase" => {
            let mut s = String::new();
            for w in &words {
                let mut c = w.chars();
                match c.next() {
                    Some(ch) => {
                        s.push(ch.to_uppercase().next().unwrap_or(ch));
                        s.push_str(&c.as_str().to_lowercase());
                    }
                    None => {}
                }
            }
            s
        }
        "kebab-case" => words.join("-").to_lowercase(),
        _ => words.join("_").to_lowercase(), // snake_case or default
    };

    if joined.len() > 100 {
        let truncated = &joined[..100.min(joined.len())];
        let cut = match scheme {
            "camelCase" | "PascalCase" => {
                truncated.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string()
            }
            _ => {
                truncated.trim_end_matches(|c: char| c == '_' || c == '-').to_string()
            }
        };
        return cut;
    }

    joined.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect()
}
