export interface LlmConfig {
  server_url: string;
  model_name: string;
  max_parallel: number;
  context_threshold: number;
  max_context_tokens: number;
  temperature: number;
  naming_scheme: string;
}

export interface PdfMetadata {
  title: string | null;
  author: string | null;
  page_count: number | null;
}

export interface FileInfo {
  path: string;
  name: string;
  extension: string;
  size: number;
  created: string;
  modified: string;
  content_preview: string;
  pdf_metadata: PdfMetadata | null;
}

export type FileStatus = "pending" | "processing" | "reviewing" | "accepted" | "rejected" | "failed" | "renamed";

export interface FileState {
  file: FileInfo;
  suggestion: string | null;
  attempt: number;
  status: FileStatus;
  error: string | null;
  newPath: string | null;
  previouslyRenamed: boolean;
  previousNewPath: string | null;
}

export interface SessionInfo {
  id: string;
  token_usage: number;
  token_percent: number;
  files_processed: number;
}

export interface RenameEntry {
  old_path: string;
  new_path: string;
  timestamp: string;
  naming_scheme: string;
}

export interface SortEntry {
  file_path: string;
  target_folder: string;
  reason: string;
}

export type SortMode = "existing" | "suggest";
