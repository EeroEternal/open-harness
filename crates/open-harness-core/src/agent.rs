use crate::model::{ModelConfig, ModelProvider, ProviderKind};
use crate::session::AccessMode;
use crate::stream::{ChatCompletionMessage, CompletionResult};
use crate::tools::{ExecutionMode, builtin_tool_schemas, execute_tool_async};
use anyhow::Context;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Incremental assistant text delta (streamed live to the UI).
    Delta(String),
    ToolExecuted {
        tool_name: String,
        args_json: String,
        result: String,
        duration_ms: u64,
    },
    FinalAnswer(CompletionResult),
    /// User pressed Stop; generation was cancelled.
    Stopped,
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

// --- SSE streaming structs (tool calls arrive as fragmented deltas) ---
#[derive(Debug, Deserialize)]
struct AgentStreamChunk {
    #[serde(default)]
    choices: Vec<AgentStreamChoice>,
    #[serde(default)]
    usage: Option<AgentUsage>,
}
#[derive(Debug, Deserialize)]
struct AgentStreamChoice {
    #[serde(default)]
    delta: AgentStreamDelta,
}
#[derive(Debug, Default, Deserialize)]
struct AgentStreamDelta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<AgentStreamToolCall>>,
}
#[derive(Debug, Deserialize)]
struct AgentStreamToolCall {
    index: usize,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<AgentStreamToolCallFn>,
}
#[derive(Debug, Default, Deserialize)]
struct AgentStreamToolCallFn {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

fn system_prompt_for(workspace_root: &std::path::Path, mode: AccessMode, exec_mode: ExecutionMode) -> String {
    let base = format!(
        "You are Open Harness, a pure-Rust coding agent working in `{}` (access: {}, execution: {}).",
        workspace_root.display(),
        mode.label(),
        exec_mode.label()
    );
    match exec_mode {
        ExecutionMode::Standard => format!(
            "{base} Use workspace tools when reading, editing, searching, or running commands, then answer concisely in Markdown."
        ),
        ExecutionMode::Plan => format!(
            "{base} You are in Plan mode (read-only). Inspect the codebase using read-only tools and output a clear, actionable step-by-step plan without modifying files."
        ),
        ExecutionMode::AgentTeamwork => format!(
            "{base} You are the coordinator in Agent Teamwork mode. For complex tasks, delegate focused research, code review, or verification subtasks via `run_subagent`, then synthesize the results concisely in Markdown."
        ),
    }
}

/// Runs an isolated specialist sub-agent (no nested `run_subagent`, read-only inspection)
/// and returns its final concise summary to the parent coordinator.
#[allow(clippy::too_many_arguments)]
async fn run_subagent_loop(
    http: &reqwest::Client,
    url: &str,
    api_key: &str,
    model_name: &str,
    workspace_root: &std::path::Path,
    role: &str,
    task: &str,
    cancel: &Arc<AtomicBool>,
) -> String {
    let tools = builtin_tool_schemas(AccessMode::ReadOnly, ExecutionMode::Standard);
    let mut msgs = vec![
        AgentMessage {
            role: "system".into(),
            content: Some(format!(
                "You are a specialist sub-agent ({role}) working inside `{}`. Use read-only tools (`list_dir`, `read_file`, `grep_search`) to complete the delegated subtask and report concise, evidence-backed findings.",
                workspace_root.display()
            )),
            tool_calls: None,
            tool_call_id: None,
        },
        AgentMessage {
            role: "user".into(),
            content: Some(task.into()),
            tool_calls: None,
            tool_call_id: None,
        },
    ];

    for _step in 0..6 {
        if cancel.load(Ordering::Relaxed) {
            return format!("[Sub-agent: {role} cancelled]");
        }
        let body = json!({
            "model": model_name,
            "messages": msgs,
            "tools": tools,
        });
        let mut req = http.post(url).json(&body);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }
        let Ok(resp) = req.send().await else {
            return format!("[Sub-agent {role} failed to reach provider]");
        };
        if !resp.status().is_success() {
            return format!("[Sub-agent {role} provider error: {}]", resp.status());
        }
        let Ok(parsed) = resp.json::<AgentChatResponse>().await else {
            return format!("[Sub-agent {role} failed to parse response]");
        };
        let Some(choice) = parsed.choices.into_iter().next() else {
            break;
        };
        let tool_calls = choice.message.tool_calls.unwrap_or_default();
        if tool_calls.is_empty() {
            let reply = choice.message.content.unwrap_or_default();
            return format!("[Sub-agent: {role}]\n{reply}");
        }

        msgs.push(AgentMessage {
            role: "assistant".into(),
            content: choice.message.content,
            tool_calls: Some(tool_calls.clone()),
            tool_call_id: None,
        });

        for tc in tool_calls {
            let result = execute_tool_async(
                &tc.function.name,
                &tc.function.arguments,
                workspace_root,
                AccessMode::ReadOnly,
            )
            .await;
            msgs.push(AgentMessage {
                role: "tool".into(),
                content: Some(result),
                tool_calls: None,
                tool_call_id: Some(tc.id),
            });
        }
    }

    format!("[Sub-agent: {role}] Reached step limit (6) without final summary.")
}

/// Runs a pure-Rust multi-turn Tool-Calling Agent Loop with interactive approval,
/// OS-level write sandboxing, command timeouts, and Agent Teamwork sub-agents.
pub fn spawn_agent_loop(
    provider: ModelProvider,
    model: ModelConfig,
    history: Vec<ChatCompletionMessage>,
    workspace_root: PathBuf,
    mode: AccessMode,
    exec_mode: ExecutionMode,
    cancel: Arc<AtomicBool>,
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

        let effective_mode = if exec_mode == ExecutionMode::Plan {
            AccessMode::ReadOnly
        } else {
            mode
        };
        let max_steps = match exec_mode {
            ExecutionMode::Standard => 12,
            ExecutionMode::Plan => 10,
            ExecutionMode::AgentTeamwork => 20,
        };

        let http = reqwest::Client::new();
        let url = format!("{}/chat/completions", provider.base_url.trim_end_matches('/'));
        let tools = builtin_tool_schemas(effective_mode, exec_mode);

        let mut msgs: Vec<AgentMessage> = vec![AgentMessage {
            role: "system".into(),
            content: Some(system_prompt_for(&workspace_root, effective_mode, exec_mode)),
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
        // Accumulated assistant text across all steps, streamed live via `AgentEvent::Delta`.
        let mut full_response_text = String::new();

        for _step in 0..max_steps {
            if cancel.load(Ordering::Relaxed) {
                let _ = tx.send(AgentEvent::Stopped);
                return;
            }
            let body = json!({
                "model": model.model_name,
                "messages": msgs,
                "tools": tools,
                "stream": true,
                "stream_options": { "include_usage": true },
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

            // Consume the SSE stream, emitting live text deltas and assembling
            // fragmented tool-call deltas (OpenAI-compatible streaming protocol).
            let mut byte_stream = resp.bytes_stream();
            let mut buf = String::new();
            let mut step_content = String::new();
            let mut tc_fragments: Vec<Option<(String, String, String)>> = Vec::new();
            let mut step_usage: Option<AgentUsage> = None;

            loop {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(AgentEvent::Stopped);
                    return;
                }
                // Await the next chunk with a short timeout so cancellation is
                // noticed promptly even while the provider is slowly streaming.
                let chunk_res = tokio::time::timeout(
                    std::time::Duration::from_millis(250),
                    byte_stream.next(),
                )
                .await;
                let chunk_res = match chunk_res {
                    Ok(c) => c,
                    Err(_elapsed) => continue,
                };
                let Some(chunk_res) = chunk_res else {
                    break;
                };
                let Ok(bytes) = chunk_res else {
                    break;
                };
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(nl) = buf.find('\n') {
                    let line = buf[..nl].to_string();
                    buf.drain(..=nl);
                    let Some(payload) = line.trim().strip_prefix("data:") else {
                        continue;
                    };
                    let payload = payload.trim();
                    if payload.is_empty() {
                        continue;
                    }
                    if payload == "[DONE]" {
                        buf.clear();
                        break;
                    }
                    let Ok(chunk) = serde_json::from_str::<AgentStreamChunk>(payload) else {
                        continue;
                    };
                    if let Some(u) = chunk.usage {
                        step_usage = Some(u);
                    }
                    for choice in chunk.choices {
                        let delta = choice.delta;
                        if let Some(c) = delta.content.filter(|s| !s.is_empty()) {
                            step_content.push_str(&c);
                            full_response_text.push_str(&c);
                            let _ = tx.send(AgentEvent::Delta(c));
                        }
                        if let Some(tcs) = delta.tool_calls {
                            for tc in tcs {
                                let idx = tc.index;
                                if idx >= tc_fragments.len() {
                                    tc_fragments.resize(idx + 1, None);
                                }
                                let slot =
                                    tc_fragments[idx].get_or_insert_with(|| (String::new(), String::new(), String::new()));
                                if let Some(id) = tc.id {
                                    slot.0 = id;
                                }
                                if let Some(f) = tc.function {
                                    if let Some(n) = f.name {
                                        slot.1 = n;
                                    }
                                    if let Some(a) = f.arguments {
                                        slot.2.push_str(&a);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(u) = step_usage {
                total_prompt += u.prompt_tokens;
                total_comp += u.completion_tokens;
                total_all = total_all.max(u.total_tokens.max(u.prompt_tokens + u.completion_tokens));
                total_cached += u.prompt_tokens_details.map(|d| d.cached_tokens).unwrap_or(0);
            }

            let tool_calls: Vec<ToolCallMsg> = tc_fragments
                .into_iter()
                .filter_map(|slot|
                    slot.map(|(id, name, args)| ToolCallMsg {
                        id,
                        kind: "function".into(),
                        function: ToolCallFunction {
                            name,
                            arguments: args,
                        },
                    })
                )
                .collect();
            if tool_calls.is_empty() {
                let content = std::mem::take(&mut full_response_text);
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
                content: Some(step_content),
                tool_calls: Some(tool_calls.clone()),
                tool_call_id: None,
            });

            for tc in tool_calls {
                // Human-in-the-loop approval for run_bash in Workspace Write mode
                if tc.function.name == "run_bash" && effective_mode == AccessMode::Standard {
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
                let result = if tc.function.name == "run_subagent"
                    && exec_mode == ExecutionMode::AgentTeamwork
                {
                    let args: Value =
                        serde_json::from_str(&tc.function.arguments).unwrap_or_else(|_| json!({}));
                    let role = args
                        .get("role")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Specialist");
                    let task = args.get("task").and_then(|v| v.as_str()).unwrap_or("");
                    run_subagent_loop(
                        &http,
                        &url,
                        &api_key,
                        &model.model_name,
                        &workspace_root,
                        role,
                        task,
                        &cancel,
                    )
                    .await
                } else {
                    execute_tool_async(
                        &tc.function.name,
                        &tc.function.arguments,
                        &workspace_root,
                        effective_mode,
                    )
                    .await
                };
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

        let _ = tx.send(AgentEvent::Error(format!(
            "Agent reached max tool turns ({max_steps})."
        )));
    });

    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{execute_tool, run_bash_async};

    fn schema_names(mode: AccessMode, exec: ExecutionMode) -> Vec<String> {
        builtin_tool_schemas(mode, exec)
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["function"]["name"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn tool_schemas_filter_by_access_and_execution_mode() {
        let ro = schema_names(AccessMode::ReadOnly, ExecutionMode::Standard);
        assert_eq!(ro, vec!["list_dir", "read_file", "grep_search"]);

        let plan = schema_names(AccessMode::FullAccess, ExecutionMode::Plan);
        assert_eq!(plan, vec!["list_dir", "read_file", "grep_search"]);

        let std_write = schema_names(AccessMode::Standard, ExecutionMode::Standard);
        assert!(std_write.contains(&"write_file".to_string()));
        assert!(std_write.contains(&"run_bash".to_string()));
        assert!(!std_write.contains(&"run_subagent".to_string()));

        let teamwork = schema_names(AccessMode::Standard, ExecutionMode::AgentTeamwork);
        assert!(teamwork.contains(&"run_subagent".to_string()));
    }

    #[test]
    fn read_only_denies_write_workspace_write_confines_and_full_access_allows_external() {
        let dir = std::env::temp_dir().join(format!("open-harness-ws-{}", uuid::Uuid::new_v4()));
        let outside =
            std::env::temp_dir().join(format!("open-harness-ext-{}.txt", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let bash_res =
            execute_tool("run_bash", r#"{"command":"echo hi"}"#, &dir, AccessMode::ReadOnly);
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
            &json!({ "file_path": outside.to_string_lossy() }).to_string(),
            &dir,
            AccessMode::Standard,
        );
        assert!(escape.contains("escapes workspace boundary"));

        // Full access allows absolute paths outside workspace
        let full_w = execute_tool(
            "write_file",
            &json!({ "file_path": outside.to_string_lossy(), "content": "external ok" }).to_string(),
            &dir,
            AccessMode::FullAccess,
        );
        assert!(full_w.contains("Wrote"));
        let full_r = execute_tool(
            "read_file",
            &json!({ "file_path": outside.to_string_lossy() }).to_string(),
            &dir,
            AccessMode::FullAccess,
        );
        assert!(full_r.contains("external ok"));

        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn run_bash_enforces_timeout_and_macos_seatbelt_sandbox() {
        let dir = std::env::temp_dir().join(format!("open-harness-sb-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        // Timeout protection
        let timed_out = run_bash_async("sleep 5", &dir, AccessMode::FullAccess, 1).await;
        assert!(timed_out.contains("timed out"));

        // Normal command inside workspace works
        let ok = run_bash_async("echo sandbox_ok > inside.txt && cat inside.txt", &dir, AccessMode::Standard, 10).await;
        assert!(ok.contains("sandbox_ok"));

        // On macOS, Seatbelt denies writing outside workspace/tmp (e.g. $HOME)
        #[cfg(target_os = "macos")]
        if std::path::Path::new("/usr/bin/sandbox-exec").exists()
            && let Ok(home) = std::env::var("HOME")
        {
            let probe = format!("{}/.open-harness-seatbelt-probe-{}", home, uuid::Uuid::new_v4());
            let cmd = format!("touch '{}'", probe);
            let res = run_bash_async(&cmd, &dir, AccessMode::Standard, 10).await;
            assert!(
                !std::path::Path::new(&probe).exists(),
                "Seatbelt should block writes outside workspace, got: {res}"
            );
        }

        let _ = std::fs::remove_dir_all(dir);
    }
}
