use crate::model::{ModelConfig, ModelProvider, ProviderKind};
use crate::session::AccessMode;
use crate::stream::{ChatCompletionMessage, CompletionResult};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc, oneshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    AllowOnce,
    Reject,
}

pub enum AgentEvent {
    ApprovalRequired {
        tool_name: String,
        reason: String,
        responder: Arc<Mutex<Option<oneshot::Sender<ApprovalDecision>>>>,
    },
    ToolExecuted {
        tool_name: String,
        args_json: String,
        result: String,
        duration_ms: u64,
    },
    FinalAnswer(CompletionResult),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ToolCallMsg {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    function: ToolCallFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ToolCallFunction {
    name: String,
    arguments: String,
}

#[derive(Debug, Serialize)]
struct AgentMessage {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<ToolCallMsg>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AgentChatResponse {
    choices: Vec<AgentChoice>,
    #[serde(default)]
    usage: Option<AgentUsage>,
}

#[derive(Debug, Deserialize)]
struct AgentChoice {
    message: AgentMessageOut,
}

#[derive(Debug, Deserialize)]
struct AgentMessageOut {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCallMsg>>,
}

#[derive(Debug, Deserialize)]
struct AgentUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    #[serde(default)]
    total_tokens: u64,
    #[serde(default)]
    prompt_tokens_details: Option<AgentPromptDetails>,
}

#[derive(Debug, Deserialize)]
struct AgentPromptDetails {
    #[serde(default)]
    cached_tokens: u64,
}

pub fn builtin_tool_schemas() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and subdirectories in a workspace directory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Relative path inside workspace (empty for root)." }
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 text file inside the workspace with line numbers.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root." },
                        "offset": { "type": "integer", "description": "1-based start line (default 1)." },
                        "limit": { "type": "integer", "description": "Max lines to return (default 150)." }
                    },
                    "required": ["file_path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a UTF-8 file inside the workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root." },
                        "content": { "type": "string", "description": "Full file content to write." }
                    },
                    "required": ["file_path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace an exact target string in an existing workspace file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path relative to workspace root." },
                        "target": { "type": "string", "description": "Exact existing text to replace." },
                        "replacement": { "type": "string", "description": "Replacement text." }
                    },
                    "required": ["file_path", "target", "replacement"]
                }
            }
        },
        {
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
        },
        {
            "type": "function",
            "function": {
                "name": "run_bash",
                "description": "Execute a shell command in the workspace root (denied in Read Only mode; asks approval in Workspace Write mode).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command to execute." }
                    },
                    "required": ["command"]
                }
            }
        }
    ])
}

/// Resolves a relative path safely inside `workspace_root` (rejects `..` traversal).
fn safe_workspace_path(workspace_root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("Path `{}` escapes workspace boundary.", rel));
    }
    Ok(workspace_root.join(p))
}

/// Executes one pure-Rust workspace tool with access-mode enforcement.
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
            let dir = match safe_workspace_path(workspace_root, rel) {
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
            let path = match safe_workspace_path(workspace_root, rel) {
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
            let path = match safe_workspace_path(workspace_root, rel) {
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
            let path = match safe_workspace_path(workspace_root, rel) {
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

/// Runs a pure-Rust multi-turn Tool-Calling Agent Loop with interactive approval support.
pub fn spawn_agent_loop(
    provider: ModelProvider,
    model: ModelConfig,
    history: Vec<ChatCompletionMessage>,
    workspace_root: PathBuf,
    mode: AccessMode,
) -> mpsc::UnboundedReceiver<AgentEvent> {
    let (tx, rx) = mpsc::unbounded_channel();

    tokio::spawn(async move {
        let api_key = provider.resolved_api_key();
        if api_key.is_empty() && provider.kind != ProviderKind::OpenAICompatible {
            let content = format!(
                "[Offline / Demo Mode — set `{}` or configure key in Settings → Models for {}]",
                provider.api_key_env, model.display_name
            );
            let _ = tx.send(AgentEvent::FinalAnswer(CompletionResult {
                content,
                prompt_tokens: 0,
                completion_tokens: 0,
                total_tokens: 0,
                cached_tokens: 0,
            }));
            return;
        }

        let http = reqwest::Client::new();
        let url = format!("{}/chat/completions", provider.base_url.trim_end_matches('/'));
        let tools = builtin_tool_schemas();

        let mut msgs: Vec<AgentMessage> = vec![AgentMessage {
            role: "system".into(),
            content: Some(format!(
                "You are Open Harness, a pure-Rust coding agent working in `{}` (mode: {}). Use workspace tools when reading, editing, searching, or running commands, then answer concisely in Markdown.",
                workspace_root.display(),
                mode.label()
            )),
            tool_calls: None,
            tool_call_id: None,
        }];
        for m in history {
            msgs.push(AgentMessage {
                role: m.role,
                content: Some(m.content),
                tool_calls: None,
                tool_call_id: None,
            });
        }

        let mut total_prompt = 0u64;
        let mut total_comp = 0u64;
        let mut total_all = 0u64;
        let mut total_cached = 0u64;

        for _step in 0..10 {
            let body = json!({
                "model": model.model_name,
                "messages": msgs,
                "tools": tools,
            });
            let mut req = http.post(&url).json(&body);
            if !api_key.is_empty() {
                req = req.bearer_auth(&api_key);
            }
            let resp = match req
                .send()
                .await
                .with_context(|| format!("Failed to reach {}", url))
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(AgentEvent::Error(e.to_string()));
                    return;
                }
            };
            let status = resp.status();
            if !status.is_success() {
                let err_text = resp.text().await.unwrap_or_default();
                let _ = tx.send(AgentEvent::Error(format!(
                    "Provider error ({}): {}",
                    status, err_text
                )));
                return;
            }
            let parsed: AgentChatResponse = match resp.json().await {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(AgentEvent::Error(format!("Parse error: {}", e)));
                    return;
                }
            };
            if let Some(u) = parsed.usage {
                total_prompt += u.prompt_tokens;
                total_comp += u.completion_tokens;
                total_all = total_all.max(u.total_tokens.max(u.prompt_tokens + u.completion_tokens));
                total_cached += u.prompt_tokens_details.map(|d| d.cached_tokens).unwrap_or(0);
            }

            let Some(choice) = parsed.choices.into_iter().next() else {
                break;
            };
            let tool_calls = choice.message.tool_calls.unwrap_or_default();
            if tool_calls.is_empty() {
                let content = choice.message.content.unwrap_or_default();
                let _ = tx.send(AgentEvent::FinalAnswer(CompletionResult {
                    content,
                    prompt_tokens: total_prompt,
                    completion_tokens: total_comp,
                    total_tokens: total_all.max(total_prompt + total_comp),
                    cached_tokens: total_cached,
                }));
                return;
            }

            msgs.push(AgentMessage {
                role: "assistant".into(),
                content: choice.message.content,
                tool_calls: Some(tool_calls.clone()),
                tool_call_id: None,
            });

            for tc in tool_calls {
                // Human-in-the-loop approval for run_bash in Workspace Write mode
                if tc.function.name == "run_bash" && mode == AccessMode::Standard {
                    let (resp_tx, resp_rx) = oneshot::channel();
                    let _ = tx.send(AgentEvent::ApprovalRequired {
                        tool_name: tc.function.name.clone(),
                        reason: tc.function.arguments.clone(),
                        responder: Arc::new(Mutex::new(Some(resp_tx))),
                    });
                    let decision = resp_rx.await.unwrap_or(ApprovalDecision::Reject);
                    if decision == ApprovalDecision::Reject {
                        let denied = "User rejected shell command execution.".to_string();
                        let _ = tx.send(AgentEvent::ToolExecuted {
                            tool_name: tc.function.name.clone(),
                            args_json: tc.function.arguments.clone(),
                            result: denied.clone(),
                            duration_ms: 1,
                        });
                        msgs.push(AgentMessage {
                            role: "tool".into(),
                            content: Some(denied),
                            tool_calls: None,
                            tool_call_id: Some(tc.id),
                        });
                        continue;
                    }
                }

                let t0 = std::time::Instant::now();
                let result = execute_tool(
                    &tc.function.name,
                    &tc.function.arguments,
                    &workspace_root,
                    mode,
                );
                let dur = t0.elapsed().as_millis().max(1) as u64;
                let _ = tx.send(AgentEvent::ToolExecuted {
                    tool_name: tc.function.name.clone(),
                    args_json: tc.function.arguments.clone(),
                    result: result.clone(),
                    duration_ms: dur,
                });
                msgs.push(AgentMessage {
                    role: "tool".into(),
                    content: Some(result),
                    tool_calls: None,
                    tool_call_id: Some(tc.id),
                });
            }
        }

        let _ = tx.send(AgentEvent::Error("Agent reached max tool turns (10).".into()));
    });

    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_denies_write_and_bash_while_workspace_write_allows_edit() {
        let dir = std::env::temp_dir().join(format!("open-harness-agent-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let bash_res = execute_tool("run_bash", r#"{"command":"echo hi"}"#, &dir, AccessMode::ReadOnly);
        assert!(bash_res.contains("Denied"));

        let ro_write = execute_tool(
            "write_file",
            r#"{"file_path":"a.txt","content":"hello"}"#,
            &dir,
            AccessMode::ReadOnly,
        );
        assert!(ro_write.contains("Denied"));

        let w = execute_tool(
            "write_file",
            r#"{"file_path":"a.txt","content":"hello world"}"#,
            &dir,
            AccessMode::Standard,
        );
        assert!(w.contains("Wrote"));

        let e = execute_tool(
            "edit_file",
            r#"{"file_path":"a.txt","target":"world","replacement":"rust"}"#,
            &dir,
            AccessMode::Standard,
        );
        assert!(e.contains("Updated"));

        let r = execute_tool("read_file", r#"{"file_path":"a.txt"}"#, &dir, AccessMode::ReadOnly);
        assert!(r.contains("hello rust"));

        let escape = execute_tool(
            "read_file",
            r#"{"file_path":"../etc/passwd"}"#,
            &dir,
            AccessMode::ReadOnly,
        );
        assert!(escape.contains("escapes workspace boundary"));

        let _ = std::fs::remove_dir_all(dir);
    }
}
