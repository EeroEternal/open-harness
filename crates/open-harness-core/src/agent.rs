use crate::model::{ModelConfig, ModelProvider, ProviderKind};
use crate::session::AccessMode;
use crate::stream::{ChatCompletionMessage, CompletionResult};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum AgentEvent {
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
                "description": "Read a UTF-8 text file inside the workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "Path to file relative to workspace root." },
                        "limit": { "type": "integer", "description": "Max lines to return (default 150)." }
                    },
                    "required": ["file_path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "grep_search",
                "description": "Search for a text substring in workspace files.",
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
                "description": "Execute a shell command in the workspace root (denied in Read Only mode).",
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

/// Executes one built-in workspace tool with access-mode enforcement.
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
            let dir = workspace_root.join(rel);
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
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(150) as usize;
            let path = workspace_root.join(rel);
            match std::fs::read_to_string(&path) {
                Ok(text) => text
                    .lines()
                    .take(limit)
                    .enumerate()
                    .map(|(i, l)| format!("{}: {}", i + 1, l))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(e) => format!("Error reading {}: {}", path.display(), e),
            }
        }
        "grep_search" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            if query.is_empty() {
                return "Empty query.".into();
            }
            let out = std::process::Command::new("grep")
                .args(["-rn", "--exclude-dir=target", "--exclude-dir=.git", query, "."])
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
                return "Denied: session is in Read Only mode. Switch to Workspace Write or Full access to run shell commands.".into();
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

/// Runs a multi-turn OpenAI-compatible Tool-Calling Agent Loop in pure Rust.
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
                "You are Open Harness, an expert coding agent working in `{}` (mode: {}). Use tools when inspecting files or running commands, then answer concisely in Markdown.",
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

        for _step in 0..8 {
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

        let _ = tx.send(AgentEvent::Error("Agent reached max tool turns (8).".into()));
    });

    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_denies_bash_and_allows_list_dir() {
        let tmp = std::env::temp_dir();
        let bash_res = execute_tool("run_bash", r#"{"command":"echo hi"}"#, &tmp, AccessMode::ReadOnly);
        assert!(bash_res.contains("Denied"));

        let list_res = execute_tool("list_dir", r#"{"path":""}"#, &tmp, AccessMode::ReadOnly);
        assert!(!list_res.starts_with("Error"));
    }
}
