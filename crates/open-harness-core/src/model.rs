use serde::{Deserialize, Serialize};

/// Supported LLM API backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    DeepSeek,
    OpenAI,
    Anthropic,
    Gemini,
    OpenAICompatible,
}

impl ProviderKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::DeepSeek => "DeepSeek",
            Self::OpenAI => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Gemini",
            Self::OpenAICompatible => "OpenAI Compatible",
        }
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            Self::DeepSeek => "https://api.deepseek.com/v1",
            Self::OpenAI => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::OpenAICompatible => "http://localhost:11434/v1",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProvider {
    pub id: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub api_key_env: String,
    #[serde(default)]
    pub api_key: Option<String>,
}

impl ModelProvider {
    pub fn resolved_api_key(&self) -> String {
        if let Some(k) = &self.api_key {
            if !k.trim().is_empty() {
                return k.trim().to_string();
            }
        }
        std::env::var(&self.api_key_env).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub id: String,
    pub display_name: String,
    pub provider_id: String,
    pub model_name: String,
    pub context_window: u64,
    pub supports_reasoning: bool,
}

/// Default multi-model catalog (DeepSeek, Gemini, Anthropic, OpenAI, Local).
pub fn default_providers() -> Vec<ModelProvider> {
    vec![
        ModelProvider {
            id: "deepseek".into(),
            kind: ProviderKind::DeepSeek,
            base_url: ProviderKind::DeepSeek.default_base_url().into(),
            api_key_env: "DEEPSEEK_API_KEY".into(),
            api_key: None,
        },
        ModelProvider {
            id: "gemini".into(),
            kind: ProviderKind::Gemini,
            base_url: ProviderKind::Gemini.default_base_url().into(),
            api_key_env: "GEMINI_API_KEY".into(),
            api_key: None,
        },
        ModelProvider {
            id: "anthropic".into(),
            kind: ProviderKind::Anthropic,
            base_url: ProviderKind::Anthropic.default_base_url().into(),
            api_key_env: "ANTHROPIC_API_KEY".into(),
            api_key: None,
        },
        ModelProvider {
            id: "openai".into(),
            kind: ProviderKind::OpenAI,
            base_url: ProviderKind::OpenAI.default_base_url().into(),
            api_key_env: "OPENAI_API_KEY".into(),
            api_key: None,
        },
        ModelProvider {
            id: "local".into(),
            kind: ProviderKind::OpenAICompatible,
            base_url: "http://127.0.0.1:8000/v1".into(),
            api_key_env: "LOCAL_API_KEY".into(),
            api_key: None,
        },
    ]
}

pub fn default_models() -> Vec<ModelConfig> {
    vec![
        ModelConfig {
            id: "gemini-4-hydrogen".into(),
            display_name: "Gemini 4 Hydrogen".into(),
            provider_id: "gemini".into(),
            model_name: "gemini-4-hydrogen".into(),
            context_window: 1_000_000,
            supports_reasoning: true,
        },
        ModelConfig {
            id: "gemini-4-neon".into(),
            display_name: "Gemini 4 Neon".into(),
            provider_id: "gemini".into(),
            model_name: "gemini-4-neon".into(),
            context_window: 1_000_000,
            supports_reasoning: true,
        },
        ModelConfig {
            id: "deepseek-reasoner".into(),
            display_name: "DeepSeek R1".into(),
            provider_id: "deepseek".into(),
            model_name: "deepseek-reasoner".into(),
            context_window: 128_000,
            supports_reasoning: true,
        },
        ModelConfig {
            id: "deepseek-chat".into(),
            display_name: "DeepSeek V3".into(),
            provider_id: "deepseek".into(),
            model_name: "deepseek-chat".into(),
            context_window: 128_000,
            supports_reasoning: false,
        },
        ModelConfig {
            id: "claude-sonnet".into(),
            display_name: "Claude 4 Sonnet".into(),
            provider_id: "anthropic".into(),
            model_name: "claude-sonnet-4-20250514".into(),
            context_window: 200_000,
            supports_reasoning: true,
        },
        ModelConfig {
            id: "gpt-4o".into(),
            display_name: "GPT-4o".into(),
            provider_id: "openai".into(),
            model_name: "gpt-4o".into(),
            context_window: 128_000,
            supports_reasoning: false,
        },
    ]
}
