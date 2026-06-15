# Smart Renamer

> ⚠️ **Disclaimer:** This project was written entirely using an LLM (Large Language Model).

A desktop application that uses a **local LLM** (like LM Studio) to intelligently rename and organize your files based on their content. Simply select files or folders, and the app will suggest descriptive, meaningful filenames using AI-powered analysis.

## Features

- **AI-Powered Renaming** — Send file metadata and content previews to a local LLM to generate descriptive filenames
- **Content-Based Sorting** — Automatically organize files into subfolders based on their content
- **Rename History** — Tracks all rename operations in a local SQLite database
- **Multiple Naming Schemes** — Supports `snake_case`, `camelCase`, `PascalCase`, and `kebab-case`
- **Local-First** — No cloud dependency; works entirely with your own local LLM server
- **PDF Content Extraction** — Automatically extracts text previews from PDFs for better AI suggestions

## Tech Stack

- **Frontend:** Svelte 5, SvelteKit, TypeScript, Vite 6
- **Backend:** Rust, Tauri v2
- **HTTP Client:** `reqwest` for LLM communication
- **PDF Parsing:** `pdf-extract` crate
- **Database:** SQLite (`rusqlite`) for rename history
- **Styling:** Custom CSS with Space Grotesk font

## Prerequisites

- [Deno](https://deno.land/) (used as the task runner)
- [Node.js](https://nodejs.org/) and npm (for frontend dependencies)
- [Rust](https://www.rust-lang.org/) toolchain (for Tauri)
- A local LLM server running with an OpenAI-compatible API (e.g., [LM Studio](https://lmstudio.ai/))
  - Default endpoint: `http://localhost:1234/v1`

## Installation

1. Clone the repository:
   ```bash
   git clone https://github.com/yourusername/smart-renamer.git
   cd smart-renamer
   ```

2. Install frontend dependencies:
   ```bash
   npm install
   ```

3. Ensure you have a local LLM server running (e.g., LM Studio) with an OpenAI-compatible API at `http://localhost:1234/v1`.

## Development

Start the frontend dev server:
```bash
deno task dev
```

Start the full Tauri app in development mode:
```bash
deno task tauri dev
```

Run Svelte type checking:
```bash
deno task check
```

Preview the production build:
```bash
deno task preview
```

## Building

Build the frontend for production:
```bash
deno task build
```

Build the Tauri desktop app for release:
```bash
deno task tauri build
```

## Architecture

- **Frontend (`src/`)**
  - `routes/+page.svelte` — Main UI with Rename and Sort tabs
  - `lib/components/` — Reusable UI components (FileList, FileCard, Settings, SortPanel, StatusBar)
  - `lib/stores/` — Svelte stores for state management

- **Backend (`src-tauri/src/`)**
  - `commands.rs` — Core Tauri commands (analyze, suggest, rename, sort)
  - `config.rs` — LLM configuration and data structures
  - `files/` — File metadata extraction, PDF parsing, SQLite database
  - `llm/` — LLM client and session pool management

## Configuration

App settings are saved to a `smart-renamer-config.json` file in your platform's config directory:

- **Linux:** `~/.config/smart-renamer/`
- **macOS:** `~/Library/Application Support/dev.ssebigo.smart-renamer/`
- **Windows:** `%APPDATA%\dev.ssebigo.smart-renamer\`

The configuration includes your LLM server URL, API key, and preferred naming scheme.

## Database

Rename history is tracked in a local SQLite database (`smart-renamer.db`) stored in the same config directory as above.

## License

MIT
