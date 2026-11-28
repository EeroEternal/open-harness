use crate::model::{ModelConfig, ModelProvider, ProviderKind};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Serialize)]
struct OpenAIChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatCompletionMessage],
    stream: bool,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_markdown_blocks;
    use crate::model::default_models;
    use crate::storage::HarnessStore;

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
        println!(
            "=== E2E Gemini 4 Hydrogen OK ===\nprompt_tok={}, comp_tok={}, total_tok={}, cached_tok={}\nblocks={}\n---\n{}",
            res.prompt_tokens,
            res.completion_tokens,
            res.total_tokens,
            res.cached_tokens,
            blocks.len(),
            res.content
        );
    }
}
