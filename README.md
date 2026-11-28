# Open Harness (GPUI Cross-Platform Client)

A native, cross-platform (macOS / Linux / Windows) AI coding & agent harness client built with **Rust + [gpui.rs](https://www.gpui.rs/)** (Zed's GPU-accelerated UI framework), replicating the interaction model and visual design of DeepSeek Harness while supporting **multi-provider / multi-model** backends (DeepSeek, Gemini, Anthropic, OpenAI, and local OpenAI-compatible endpoints).

## Architecture

- `crates/open-harness-core`: Backend-agnostic domain model, workspace/session persistence (`~/.open-harness/workspaces.json`), multi-provider LLM client (`DeepSeek`, `Gemini`, `Anthropic`, `OpenAI`, `OpenAICompatible`), access modes (`Read Only`, `Standard mode`, `Full Access`), and trajectory/telemetry tracking.
- `crates/open-harness-ui`: Native GPUI desktop client:
  - **Left Sidebar**: Brand header, `+ New Session`, `Plugins` / `Automation tasks` / `More`, collapsible `Workspaces` tree with relative timestamps, and user footer.
  - **Main Workspace**: Session header with mode badge, `Chat` / `Trajectory` sub-tabs, native Markdown/Table/Code message stream with per-message usage & action bar, rounded composer card (`+`, access mode switcher, multi-model selector, send button), and bottom telemetry bar (`turns`, `steps`, `tok/s`, `total tok`, `Cache hit %`, `context %`).

## Run

```bash
cargo run -p open-harness-ui
```
