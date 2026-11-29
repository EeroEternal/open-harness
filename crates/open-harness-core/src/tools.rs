use crate::session::AccessMode;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// High-level session execution strategy (selected in New Session / composer bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExecutionMode {
    #[default]
    Standard,
    Plan,
    AgentTeamwork,
}

impl ExecutionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard mode",
            Self::Plan => "Plan mode",
            Self::AgentTeamwork => "Agent teamwork",
        }
    }
}

/// Returns OpenAI-compatible tool schemas filtered strictly by `AccessMode` and `ExecutionMode`.
/// - `ReadOnly` or `Plan`: only read-only tools are exposed.
/// - `Workspace Write` (`Standard`) / `FullAccess`: read + write + bash tools are exposed.
/// - `AgentTeamwork`: additionally exposes `run_subagent` for delegated subtasks.
pub fn builtin_tool_schemas(mode: AccessMode, exec_mode: ExecutionMode) -> Value {
    let mut tools = vec![
        json!({
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and subdirectories in a directory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Relative path inside workspace (or absolute path in Full access)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 text file with line numbers.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root (or absolute path in Full access)." },
                        "offset": { "type": "integer", "description": "1-based start line (default 1)." },
                        "limit": { "type": "integer", "description": "Max lines to return (default 150)." }
                    },
                    "required": ["file_path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "grep_search",
                "description": "Search for a text substring across workspace files.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Substring to search for." }
                    },
                    "required": ["query"]
                }
            }
        }),
    ];

    let allow_mutations = mode != AccessMode::ReadOnly && exec_mode != ExecutionMode::Plan;
    if allow_mutations {
        tools.push(json!({
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a UTF-8 file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root (or absolute in Full access)." },
                        "content": { "type": "string", "description": "Full file content to write." }
                    },
                    "required": ["file_path", "content"]
                }
            }
        }));
        tools.push(json!({
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace an exact target string in an existing file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root (or absolute in Full access)." },
                        "target": { "type": "string", "description": "Exact existing text to replace." },
                        "replacement": { "type": "string", "description": "Replacement text." }
                    },
                    "required": ["file_path", "target", "replacement"]
                }
            }
        }));
        tools.push(json!({
            "type": "function",
            "function": {
                "name": "run_bash",
                "description": "Execute a shell command in the workspace root (sandboxed to workspace writes in Workspace Write mode; timeout-protected).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command to execute." },
                        "timeout_secs": { "type": "integer", "description": "Optional timeout in seconds (1..120, default 30)." }
                    },
                    "required": ["command"]
                }
            }
        }));
    }

    if exec_mode == ExecutionMode::AgentTeamwork {
        tools.push(json!({
            "type": "function",
            "function": {
                "name": "run_subagent",
                "description": "Delegate a focused research, review, or verification subtask to an isolated specialist sub-agent.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "role": { "type": "string", "description": "Specialist role, e.g. 'Code Reviewer', 'Architecture Analyst', 'Test Verifier'." },
                        "task": { "type": "string", "description": "Clear, self-contained task description for the sub-agent." }
                    },
                    "required": ["role", "task"]
                }
            }
        }));
    }

    Value::Array(tools)
}

/// Resolves a tool file path according to `AccessMode`:
/// - `ReadOnly` & `Standard` (`Workspace Write`): strictly confined inside `workspace_root`.
/// - `FullAccess`: allows absolute paths (with `~/` expansion) as well as relative paths.
pub fn resolve_tool_path(
    workspace_root: &Path,
    raw: &str,
    mode: AccessMode,
) -> Result<PathBuf, String> {
    if mode == AccessMode::FullAccess {
        if let Some(rest) = raw.strip_prefix("~/")
            && let Ok(home) = std::env::var("HOME")
        {
            return Ok(PathBuf::from(home).join(rest));
        }
        let p = Path::new(raw);
        if p.is_absolute() {
            return Ok(p.to_path_buf());
        }
        return Ok(workspace_root.join(p));
    }

    let p = Path::new(raw);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("Path `{}` escapes workspace boundary.", raw));
    }
    Ok(workspace_root.join(p))
}

#[cfg(target_os = "macos")]
fn build_seatbelt_profile(workspace_root: &Path) -> String {
    let canonical = workspace_root
        .canonicalize()
        .unwrap_or_else(|_| workspace_root.to_path_buf());
    let escaped = canonical
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!(
        "(version 1)\n\
         (allow default)\n\
         (deny file-write*)\n\
         (allow file-write*\n\
           (subpath \"{escaped}\")\n\
           (subpath \"/tmp\")\n\
           (subpath \"/private/tmp\")\n\
           (subpath \"/var/folders\")\n\
           (subpath \"/private/var/folders\")\n\
           (literal \"/dev/null\")\n\
           (literal \"/dev/tty\"))\n"
    )
}

/// Executes `run_bash` asynchronously with timeout protection and macOS Seatbelt write-sandbox
/// when running in `AccessMode::Standard` (`Workspace Write`).
pub async fn run_bash_async(
    cmd_str: &str,
    workspace_root: &Path,
    mode: AccessMode,
    timeout_secs: u64,
) -> String {
    if mode == AccessMode::ReadOnly {
        return "Denied: session is in Read Only mode.".into();
    }

    let clamped_secs = timeout_secs.clamp(1, 120);
    let mut cmd = build_shell_command(cmd_str, workspace_root, mode);
    cmd.kill_on_drop(true);

    match tokio::time::timeout(Duration::from_secs(clamped_secs), cmd.output()).await {
        Ok(Ok(o)) => {
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            let exit_code = o.status.code().unwrap_or(-1);
            let body: String = combined.chars().take(4000).collect();
            if exit_code == 0 {
                if body.trim().is_empty() {
                    "(exit 0)".into()
                } else {
                    body
                }
            } else {
                format!("[exit {}]\n{}", exit_code, body)
            }
        }
        Ok(Err(e)) => format!("Shell error: {}", e),
        Err(_) => format!("Error: command timed out after {}s.", clamped_secs),
    }
}

fn build_shell_command(
    cmd_str: &str,
    workspace_root: &Path,
    mode: AccessMode,
) -> tokio::process::Command {
    #[cfg(target_os = "macos")]
    if mode == AccessMode::Standard && Path::new("/usr/bin/sandbox-exec").exists() {
        let profile = build_seatbelt_profile(workspace_root);
        let mut c = tokio::process::Command::new("/usr/bin/sandbox-exec");
        c.arg("-p")
            .arg(profile)
            .arg("/bin/sh")
            .arg("-c")
            .arg(cmd_str)
            .current_dir(workspace_root);
        return c;
    }

    let _ = mode;
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(cmd_str).current_dir(workspace_root);
    c
}

/// Async tool dispatcher used by the pure-Rust agent loop.
pub async fn execute_tool_async(
    tool_name: &str,
    args_json: &str,
    workspace_root: &Path,
    mode: AccessMode,
) -> String {
    if tool_name == "run_bash" {
        let args: Value = serde_json::from_str(args_json).unwrap_or_else(|_| json!({}));
        let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
        let timeout_secs = args
            .get("timeout_secs")
            .and_then(|v| v.as_u64())
            .unwrap_or(30);
        return run_bash_async(cmd, workspace_root, mode, timeout_secs).await;
    }
    execute_tool(tool_name, args_json, workspace_root, mode)
}

/// Synchronous workspace tool executor (used for filesystem/grep tools and unit tests).
pub fn execute_tool(
    tool_name: &str,
    args_json: &str,
    workspace_root: &Path,
    mode: AccessMode,
) -> String {
    let args: Value = serde_json::from_str(args_json).unwrap_or_else(|_| json!({}));
    match tool_name {
        "list_dir" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let dir = match resolve_tool_path(workspace_root, rel, mode) {
                Ok(d) => d,
                Err(e) => return e,
            };
            match std::fs::read_dir(&dir) {
                Ok(rd) => {
                    let mut items: Vec<String> = rd
                        .flatten()
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().to_string();
                            if n.starts_with('.') {
                                return None;
                            }
                            let suffix = if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                "/"
                            } else {
                                ""
                            };
                            Some(format!("{}{}", n, suffix))
                        })
                        .collect();
                    items.sort();
                    if items.is_empty() {
                        "(empty directory)".into()
                    } else {
                        items.join("\n")
                    }
                }
                Err(e) => format!("Error listing {}: {}", dir.display(), e),
            }
        }
        "read_file" => {
            let rel = args
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as usize;
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(150) as usize;
            let path = match resolve_tool_path(workspace_root, rel, mode) {
                Ok(p) => p,
                Err(e) => return e,
            };
            match std::fs::read_to_string(&path) {
                Ok(text) => text
                    .lines()
                    .enumerate()
                    .skip(offset - 1)
                    .take(limit)
                    .map(|(i, l)| format!("{}: {}", i + 1, l))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(e) => format!("Error reading {}: {}", path.display(), e),
            }
        }
        "write_file" => {
            if mode == AccessMode::ReadOnly {
                return "Denied: session is in Read Only mode.".into();
            }
            let rel = args
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let path = match resolve_tool_path(workspace_root, rel, mode) {
                Ok(p) => p,
                Err(e) => return e,
            };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match std::fs::write(&path, content) {
                Ok(()) => format!("Wrote {} bytes to {}", content.len(), rel),
                Err(e) => format!("Error writing {}: {}", rel, e),
            }
        }
        "edit_file" => {
            if mode == AccessMode::ReadOnly {
                return "Denied: session is in Read Only mode.".into();
            }
            let rel = args
                .get("file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let replacement = args
                .get("replacement")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if target.is_empty() {
                return "Error: target cannot be empty.".into();
            }
            let path = match resolve_tool_path(workspace_root, rel, mode) {
                Ok(p) => p,
                Err(e) => return e,
            };
            match std::fs::read_to_string(&path) {
                Ok(orig) => {
                    if !orig.contains(target) {
                        return format!("Target text not found in {}", rel);
                    }
                    let updated = orig.replacen(target, replacement, 1);
                    match std::fs::write(&path, updated) {
                        Ok(()) => format!("Updated {}", rel),
                        Err(e) => format!("Error saving {}: {}", rel, e),
                    }
                }
                Err(e) => format!("Error reading {}: {}", rel, e),
            }
        }
        "grep_search" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            if query.is_empty() {
                return "Empty query.".into();
            }
            let out = std::process::Command::new("grep")
                .args([
                    "-rn",
                    "--exclude-dir=target",
                    "--exclude-dir=.git",
                    query,
                    ".",
                ])
                .current_dir(workspace_root)
                .output();
            match out {
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stdout);
                    let lines: Vec<&str> = text.lines().take(40).collect();
                    if lines.is_empty() {
                        "No matches found.".into()
                    } else {
                        lines.join("\n")
                    }
                }
                Err(e) => format!("grep error: {}", e),
            }
        }
        "run_bash" => {
            if mode == AccessMode::ReadOnly {
                return "Denied: session is in Read Only mode.".into();
            }
            let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let out = std::process::Command::new("sh")
                .arg("-c")
                .arg(cmd)
                .current_dir(workspace_root)
                .output();
            match out {
                Ok(o) => {
                    let combined = format!(
                        "{}{}",
                        String::from_utf8_lossy(&o.stdout),
                        String::from_utf8_lossy(&o.stderr)
                    );
                    combined.chars().take(4000).collect()
                }
                Err(e) => format!("Shell error: {}", e),
            }
        }
        other => format!("Unknown tool: {}", other),
    }
}
