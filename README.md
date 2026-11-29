# Open Harness (100% Pure Rust + GPUI Desktop Client)

A native, cross-platform (macOS / Linux / Windows) AI coding & agent harness client built in **100% pure Rust** using **[gpui.rs](https://www.gpui.rs/)** (Zed's GPU-accelerated UI framework) — **zero Node.js, zero Electron, zero external `dsh` subprocess**. Supports multi-provider / multi-model backends (Gemini 4 Hydrogen/Neon, DeepSeek R1/V3, Claude 4 Sonnet, GPT-4o, and custom OpenAI-compatible endpoints).

## Architecture

- `crates/open-harness-core` (Pure Rust Agent Runtime & Storage):
  - **Multi-Turn Coding Agent Loop (`agent.rs`)**: OpenAI-compatible function/tool-calling loop with 6 workspace-confined tools (`list_dir`, `read_file`, `write_file`, `edit_file`, `grep_search`, `run_bash`), path traversal protection, and `AccessMode` enforcement (`Read Only`, `Workspace Write` with interactive `oneshot` UI approval for shell commands, and `Full Access`).
  - **Streaming Client (`stream.rs`)**: Native `reqwest` + SSE streaming across `Gemini`, `DeepSeek`, `Anthropic`, `OpenAI`, and `OpenAICompatible` providers.
  - **Persistence & Search (`storage.rs`, `search_index.rs`)**: Local JSON state (`~/.open-harness/{workspaces,providers,settings,automations}.json`) plus SQLite WAL + FTS5 full-text search index and per-session draft persistence (`~/.open-harness/index.db`).
  - **Markdown AST (`markdown.rs`)**: Native parser for headings, tables, fenced code blocks, lists, and quotes.
- `crates/open-harness-ui` (Native GPUI Desktop UI):
  - **Left Sidebar**: Brand header, `+ New Session`, `Plugins` / `Automation tasks` / `More`, searchable/sortable/filterable `Workspaces` tree with context menus, and user menu (`Settings ⌘,`).
  - **Main Workspace**: Session header (`Rust Agent` status badge), `Chat` / `Trajectory` swimlane timeline with Inspector drawer, interactive approval banner (`Allow Once` / `Reject`) for gated tools, native Markdown/Table/Code message stream, rounded composer card (`+` Add/Commands menu, Access Mode switcher, Model selector + Agent teamwork toggle), and bottom telemetry bar.
  - **Right Split Panel**: `Start` launcher, `Workspace files` browser with `Attach`, interactive `Terminal`, `Browser`, and `More tools`.

## Run & Verify

```bash
# Run desktop app
cargo run -p open-harness-ui

# Run full guardrails (file-size check, clippy -D warnings, workspace unit tests)
./scripts/guardrails.sh
```
