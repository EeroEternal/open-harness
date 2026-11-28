use crate::model::{ModelConfig, ModelProvider, ProviderKind};
use anyhow::{Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CompletionResult {
    pub content: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub cached_tokens: u64,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Delta(String),
    Done(CompletionResult),
    Error(String),
}

#[derive(Debug, Serialize)]
struct StreamOptions {
    include_usage: bool,
}

#[derive(Debug, Serialize)]
struct OpenAIChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatCompletionMessage],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<StreamOptions>,
}

#[derive(Debug, Deserialize)]
struct OpenAIChatResponse {
    choices: Vec<OpenAIChoice>,
    #[serde(default)]
    usage: Option<OpenAIUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAIChoice {
    message: OpenAIMessageOut,
}

#[derive(Debug, Deserialize)]
struct OpenAIMessageOut {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAIStreamChunk {
    #[serde(default)]
    choices: Vec<OpenAIStreamChoice>,
    #[serde(default)]
    usage: Option<OpenAIUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAIStreamChoice {
    #[serde(default)]
    delta: OpenAIStreamDelta,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAIStreamDelta {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAIUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    #[serde(default)]
    total_tokens: u64,
    #[serde(default)]
    prompt_tokens_details: Option<PromptTokensDetails>,
}

#[derive(Debug, Deserialize)]
struct PromptTokensDetails {
    #[serde(default)]
    cached_tokens: u64,
}

pub type UsageTuple = (u64, u64, u64, u64);

/// Parses one SSE `data: ...` line into optional text delta and optional usage stats.
pub fn parse_sse_data_line(line: &str) -> Option<(Option<String>, Option<UsageTuple>)> {
    let payload = line.trim().strip_prefix("data:")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let chunk: OpenAIStreamChunk = serde_json::from_str(payload).ok()?;
    let delta = chunk
        .choices
        .into_iter()
        .next()
        .and_then(|c| c.delta.content)
        .filter(|s| !s.is_empty());
    let usage = chunk.usage.map(|u| {
        (
            u.prompt_tokens,
            u.completion_tokens,
            u.total_tokens.max(u.prompt_tokens + u.completion_tokens),
            u.prompt_tokens_details
                .map(|d| d.cached_tokens)
                .unwrap_or(0),
        )
    });
    Some((delta, usage))
}

/// Unified multi-provider client.
/// Supports DeepSeek, OpenAI, Gemini (OpenAI-compat endpoint), Anthropic, and local vLLM/Ollama.
pub struct LlmClient {
    http: reqwest::Client,
}

impl Default for LlmClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LlmClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }

    pub async fn complete(
        &self,
        provider: &ModelProvider,
        model: &ModelConfig,
        messages: Vec<ChatCompletionMessage>,
    ) -> Result<CompletionResult> {
        let api_key = provider.resolved_api_key();
        if api_key.is_empty() && provider.kind != ProviderKind::OpenAICompatible {
            let content = format!(
                "[Offline / Demo Mode — set `{}` or configure key in Settings → Models for {} ({})]\n\nReceived prompt: {}",
                provider.api_key_env,
                model.display_name,
                provider.base_url,
                messages.last().map(|m| m.content.as_str()).unwrap_or("")
            );
            return Ok(CompletionResult {
                content,
                prompt_tokens: 0,
                completion_tokens: 0,
                total_tokens: 0,
                cached_tokens: 0,
            });
        }

        let url = format!("{}/chat/completions", provider.base_url.trim_end_matches('/'));
        let req_body = OpenAIChatRequest {
            model: &model.model_name,
            messages: &messages,
            stream: false,
            stream_options: None,
        };

        let mut req = self.http.post(&url).json(&req_body);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }

        let resp = req
            .send()
            .await
            .with_context(|| format!("Failed to reach {}", url))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Provider error ({}): {}", status, body);
        }

        let parsed: OpenAIChatResponse = resp.json().await?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .unwrap_or_default();
        let (prompt_tokens, completion_tokens, total_tokens, cached_tokens) = match parsed.usage {
            Some(u) => (
                u.prompt_tokens,
                u.completion_tokens,
                u.total_tokens.max(u.prompt_tokens + u.completion_tokens),
                u.prompt_tokens_details
                    .map(|d| d.cached_tokens)
                    .unwrap_or(0),
            ),
            None => {
                let est = ((content.len() / 3) as u64).max(1);
                (est, est, est * 2, 0)
            }
        };

        Ok(CompletionResult {
            content,
            prompt_tokens,
            completion_tokens,
            total_tokens,
            cached_tokens,
        })
    }

    /// Streams completion tokens over SSE (`stream: true`), emitting `StreamEvent::Delta`
    /// for each incremental token and a final `StreamEvent::Done` with usage metrics.
    pub fn complete_stream(
        &self,
        provider: ModelProvider,
        model: ModelConfig,
        messages: Vec<ChatCompletionMessage>,
    ) -> mpsc::UnboundedReceiver<StreamEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let http = self.http.clone();

        tokio::spawn(async move {
            let api_key = provider.resolved_api_key();
            if api_key.is_empty() && provider.kind != ProviderKind::OpenAICompatible {
                let content = format!(
                    "[Offline / Demo Mode — set `{}` or configure key in Settings → Models for {} ({})]\n\nReceived prompt: {}",
                    provider.api_key_env,
                    model.display_name,
                    provider.base_url,
                    messages.last().map(|m| m.content.as_str()).unwrap_or("")
                );
                let _ = tx.send(StreamEvent::Delta(content.clone()));
                let _ = tx.send(StreamEvent::Done(CompletionResult {
                    content,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    total_tokens: 0,
                    cached_tokens: 0,
                }));
                return;
            }

            let url = format!("{}/chat/completions", provider.base_url.trim_end_matches('/'));
            let req_body = OpenAIChatRequest {
                model: &model.model_name,
                messages: &messages,
                stream: true,
                stream_options: Some(StreamOptions {
                    include_usage: true,
                }),
            };

            let mut req = http.post(&url).json(&req_body);
            if !api_key.is_empty() {
                req = req.bearer_auth(api_key);
            }

            let resp = match req.send().await {
                Ok(r) => r,
                Err(err) => {
                    let _ = tx.send(StreamEvent::Error(format!("Failed to reach {}: {}", url, err)));
                    return;
                }
            };

            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                let _ = tx.send(StreamEvent::Error(format!(
                    "Provider error ({}): {}",
                    status, body
                )));
                return;
            }

            let mut full_text = String::new();
            let mut usage_tuple: Option<(u64, u64, u64, u64)> = None;
            let mut buf = String::new();
            let mut byte_stream = resp.bytes_stream();

            while let Some(chunk_res) = byte_stream.next().await {
                let Ok(bytes) = chunk_res else {
                    break;
                };
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(nl) = buf.find('\n') {
                    let line = buf[..nl].to_string();
                    buf.drain(..=nl);
                    if let Some((delta, usage)) = parse_sse_data_line(&line) {
                        if let Some(d) = delta {
                            full_text.push_str(&d);
                            let _ = tx.send(StreamEvent::Delta(d));
                        }
                        if let Some(u) = usage {
                            usage_tuple = Some(u);
                        }
                    }
                }
            }

            let (prompt_tokens, completion_tokens, total_tokens, cached_tokens) = match usage_tuple
            {
                Some(u) => u,
                None => {
                    let est = ((full_text.len() / 3) as u64).max(1);
                    (est, est, est * 2, 0)
                }
            };

            let _ = tx.send(StreamEvent::Done(CompletionResult {
                content: full_text,
                prompt_tokens,
                completion_tokens,
                total_tokens,
                cached_tokens,
            }));
        });

        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_markdown_blocks;
    use crate::model::default_models;
    use crate::storage::HarnessStore;

    #[test]
    fn parses_sse_delta_and_usage() {
        let line = r#"data: {"choices":[{"delta":{"content":"Hello "}}],"usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}"#;
        let (delta, usage) = parse_sse_data_line(line).unwrap();
        assert_eq!(delta.as_deref(), Some("Hello "));
        assert_eq!(usage, Some((10, 5, 15, 0)));
        assert!(parse_sse_data_line("data: [DONE]").is_none());
    }

    #[tokio::test]
    #[ignore]
    async fn e2e_gemini_4_hydrogen_completion() {
        let home = std::env::var("HOME").expect("HOME");
        let store = HarnessStore::new(std::path::PathBuf::from(home).join(".open-harness"));
        let providers = store.load_providers();
        let gemini = providers
            .iter()
            .find(|p| p.id == "gemini")
            .expect("gemini provider");
        let model = default_models()
            .into_iter()
            .find(|m| m.id == "gemini-4-hydrogen")
            .expect("gemini-4-hydrogen model");

        let client = LlmClient::new();
        let res = client
            .complete(
                gemini,
                &model,
                vec![ChatCompletionMessage {
                    role: "user".into(),
                    content: "用一句话介绍 Rust GPUI，并输出一个 2x2 Markdown 表格对比 GPUI 与 Electron。".into(),
                }],
            )
            .await
            .expect("gemini-4-hydrogen completion");

        assert!(!res.content.is_empty());
        assert!(res.total_tokens > 0);
        let blocks = parse_markdown_blocks(&res.content);
        assert!(!blocks.is_empty());
    }
}
