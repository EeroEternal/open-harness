use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex, mpsc, oneshot};

/// Discovers a `dsh` executable on the host.
pub fn discover_dsh_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("DSH_BIN") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return Some(p);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("dsh");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    let mac_app = PathBuf::from(
        "/Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh",
    );
    if mac_app.exists() {
        return Some(mac_app);
    }

    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_requests: Option<bool>,
    pub provider: String,
    pub model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub server_info: ServerInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SdkPromptBlock {
    Text { text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQueryParams {
    pub session_id: String,
    pub content_blocks: Vec<SdkPromptBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequestParams {
    pub session_id: String,
    pub tool_name: String,
    #[serde(default)]
    pub call_id: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequestResult {
    pub outcome: String, // "allowed-once" | "rejected" | "cancelled"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserQuestionItem {
    pub id: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserQuestionRequest {
    pub request_id: String,
    pub session_id: String,
    #[serde(default)]
    pub questions: Vec<UserQuestionItem>,
}

#[derive(Debug, Clone)]
pub enum DshIncomingEvent {
    SessionEvent { session_id: String, event: Value },
    SessionStatus { session_id: String, status: String },
    QueryCompleted { session_id: String, final_response: String },
    ApprovalRequest { rpc_id: Value, params: ApprovalRequestParams },
    UserQuestionRequest { rpc_id: Value, params: UserQuestionRequest },
    UserQuestionCancelled { request_id: String },
    SubagentStarted { parent_session_id: String, child_session_id: String },
    SubagentFinished { child_session_id: String, status: String },
    Exited(String),
}

#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'static str,
    id: u64,
    method: &'a str,
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    result: Value,
}

/// Async client driving `dsh --profile sdk` over newline-delimited JSON-RPC stdio.
pub struct DshRpcClient {
    stdin: Arc<Mutex<ChildStdin>>,
    next_id: AtomicU64,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value>>>>>,
    _child: Arc<Mutex<Child>>,
}

impl DshRpcClient {
    pub async fn spawn(
        dsh_bin: &PathBuf,
        cwd: &str,
        provider: &str,
        model: &str,
    ) -> Result<(Self, mpsc::UnboundedReceiver<DshIncomingEvent>)> {
        let mut child = Command::new(dsh_bin)
            .args(["--profile", "sdk"])
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("Failed to spawn {:?}", dsh_bin))?;

        let stdin = child.stdin.take().context("missing child stdin")?;
        let stdout = child.stdout.take().context("missing child stdout")?;

        let stdin = Arc::new(Mutex::new(stdin));
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        let pending_reader = pending.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };

                // Response to a client request
                if let Some(id_val) = msg.get("id") {
                    if let Some(method) = msg.get("method").and_then(|m| m.as_str()) {
                        // Server-to-client request (approval/request or user-question/ask)
                        if method == "approval/request" {
                            if let Some(params) = msg.get("params") {
                                if let Ok(parsed) =
                                    serde_json::from_value::<ApprovalRequestParams>(params.clone())
                                {
                                    let _ = event_tx.send(DshIncomingEvent::ApprovalRequest {
                                        rpc_id: id_val.clone(),
                                        params: parsed,
                                    });
                                }
                            }
                        } else if method == "user-question/ask" {
                            if let Some(params) = msg.get("params") {
                                if let Ok(parsed) =
                                    serde_json::from_value::<UserQuestionRequest>(params.clone())
                                {
                                    let _ = event_tx.send(DshIncomingEvent::UserQuestionRequest {
                                        rpc_id: id_val.clone(),
                                        params: parsed,
                                    });
                                }
                            }
                        }
                        continue;
                    }

                    if let Some(id_u64) = id_val.as_u64() {
                        if let Some(tx) = pending_reader.lock().await.remove(&id_u64) {
                            if let Some(err) = msg.get("error") {
                                let _ = tx.send(Err(anyhow::anyhow!("RPC error: {}", err)));
                            } else {
                                let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                            }
                        }
                    }
                    continue;
                }

                // Server notification
                if let Some(method) = msg.get("method").and_then(|m| m.as_str()) {
                    let params = msg.get("params").cloned().unwrap_or(Value::Null);
                    match method {
                        "session.event" => {
                            let sid = params
                                .get("sessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let ev = params.get("event").cloned().unwrap_or(Value::Null);
                            let _ = event_tx.send(DshIncomingEvent::SessionEvent {
                                session_id: sid,
                                event: ev,
                            });
                        }
                        "session.status" => {
                            let sid = params
                                .get("sessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let status = params
                                .get("status")
                                .and_then(|s| s.as_str())
                                .unwrap_or("idle")
                                .to_string();
                            let _ = event_tx.send(DshIncomingEvent::SessionStatus {
                                session_id: sid,
                                status,
                            });
                        }
                        "session.query.completed" => {
                            let sid = params
                                .get("sessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let final_response = params
                                .get("finalResponse")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let _ = event_tx.send(DshIncomingEvent::QueryCompleted {
                                session_id: sid,
                                final_response,
                            });
                        }
                        "subagent.started" => {
                            let parent = params
                                .get("parentSessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let child = params
                                .get("childSessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let _ = event_tx.send(DshIncomingEvent::SubagentStarted {
                                parent_session_id: parent,
                                child_session_id: child,
                            });
                        }
                        "subagent.finished" => {
                            let child = params
                                .get("childSessionId")
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let status = params
                                .get("status")
                                .and_then(|s| s.as_str())
                                .unwrap_or("ok")
                                .to_string();
                            let _ = event_tx.send(DshIncomingEvent::SubagentFinished {
                                child_session_id: child,
                                status,
                            });
                        }
                        _ => {}
                    }
                }
            }
            let _ = event_tx.send(DshIncomingEvent::Exited("dsh process closed".into()));
        });

        let client = Self {
            stdin,
            next_id: AtomicU64::new(1),
            pending,
            _child: Arc::new(Mutex::new(child)),
        };

        let init = InitializeParams {
            cwd: cwd.to_string(),
            approval_requests: Some(true),
            provider: provider.to_string(),
            model: model.to_string(),
            max_tokens: None,
        };
        let _res: InitializeResult =
            serde_json::from_value(client.call("initialize", serde_json::to_value(init)?).await?)?;

        Ok((client, event_rx))
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);

        let payload = serde_json::to_string(&JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method,
            params,
        })?;

        {
            let mut stdin = self.stdin.lock().await;
            stdin.write_all(payload.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await?;
        }

        rx.await.context("dsh rpc channel closed")?
    }

    pub async fn query(&self, session_id: &str, text: &str) -> Result<Value> {
        let params = SessionQueryParams {
            session_id: session_id.to_string(),
            content_blocks: vec![SdkPromptBlock::Text {
                text: text.to_string(),
            }],
        };
        self.call("session/query", serde_json::to_value(params)?).await
    }

    pub async fn respond_approval(&self, rpc_id: Value, outcome: &str) -> Result<()> {
        let resp = JsonRpcResponse {
            jsonrpc: "2.0",
            id: rpc_id,
            result: serde_json::to_value(ApprovalRequestResult {
                outcome: outcome.to_string(),
            })?,
        };
        let payload = serde_json::to_string(&resp)?;
        let mut stdin = self.stdin.lock().await;
        stdin.write_all(payload.as_bytes()).await?;
        stdin.write_all(b"\n").await?;
        stdin.flush().await?;
        Ok(())
    }

    pub async fn respond_user_question(&self, rpc_id: Value, result: Value) -> Result<()> {
        let resp = JsonRpcResponse {
            jsonrpc: "2.0",
            id: rpc_id,
            result,
        };
        let payload = serde_json::to_string(&resp)?;
        let mut stdin = self.stdin.lock().await;
        stdin.write_all(payload.as_bytes()).await?;
        stdin.write_all(b"\n").await?;
        stdin.flush().await?;
        Ok(())
    }

    pub async fn set_working_directory(&self, session_id: &str, path: &str) -> Result<Value> {
        self.call(
            "session/working-directory/set",
            serde_json::json!({ "sessionId": session_id, "path": path }),
        )
        .await
    }

    pub async fn resume_session(&self, session_id: &str, permission_mode: &str) -> Result<Value> {
        self.call(
            "session/resume",
            serde_json::json!({ "sessionId": session_id, "permissionMode": permission_mode }),
        )
        .await
    }

    pub async fn shutdown(&self) -> Result<()> {
        let _ = self.call("shutdown", Value::Null).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_sdk_query_matches_protocol() {
        let q = SessionQueryParams {
            session_id: "sess-1".into(),
            content_blocks: vec![SdkPromptBlock::Text {
                text: "/help".into(),
            }],
        };
        let json = serde_json::to_value(&q).unwrap();
        assert_eq!(json["sessionId"], "sess-1");
        assert_eq!(json["contentBlocks"][0]["type"], "text");
        assert_eq!(json["contentBlocks"][0]["text"], "/help");
    }

    #[test]
    fn parse_approval_request_params() {
        let raw = serde_json::json!({
            "sessionId": "s-1",
            "toolName": "bash",
            "callId": "call_123",
            "reason": "Run cargo test"
        });
        let parsed: ApprovalRequestParams = serde_json::from_value(raw).unwrap();
        assert_eq!(parsed.tool_name, "bash");
        assert_eq!(parsed.call_id.as_deref(), Some("call_123"));
    }
}
