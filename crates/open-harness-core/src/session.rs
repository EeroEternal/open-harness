use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessMode {
    ReadOnly,
    Standard,
    FullAccess,
}

impl AccessMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ReadOnly => "Read Only",
            Self::Standard => "Workspace Write",
            Self::FullAccess => "Full access",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::ReadOnly => Self::Standard,
            Self::Standard => Self::FullAccess,
            Self::FullAccess => Self::ReadOnly,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionTab {
    Chat,
    Trajectory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

/// Structured content blocks so GPUI can render rich Markdown, tables, and code natively.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ContentBlock {
    Heading { level: u8, text: String },
    Paragraph(String),
    BulletList(Vec<String>),
    NumberedList(Vec<String>),
    CodeBlock { language: String, code: String },
    Table { headers: Vec<String>, rows: Vec<Vec<String>> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub role: MessageRole,
    pub blocks: Vec<ContentBlock>,
    pub raw_markdown: String,
    pub usage_tokens: Option<u64>,
    pub elapsed_label: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrajectoryStep {
    pub step_index: usize,
    #[serde(default = "default_step_kind")]
    pub kind: String, // "TOOL" | "ASSISTANT" | "USER"
    #[serde(default = "default_turn")]
    pub turn: u32,
    pub tool_name: String,
    pub summary: String,
    #[serde(default)]
    pub payload_json: String,
    #[serde(default)]
    pub result_preview: String,
    #[serde(default)]
    pub schema_desc: String,
    #[serde(default)]
    pub started_at: String,
    pub status: String,
    pub duration_ms: u64,
    pub tokens: u64,
}

fn default_step_kind() -> String {
    "TOOL".into()
}

fn default_turn() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryStats {
    pub turns: u32,
    pub steps: u32,
    pub tokens_per_sec: f32,
    pub total_tokens_label: String,
    pub cache_hit_percent: u8,
    pub context_used_percent: u8,
}

impl Default for TelemetryStats {
    fn default() -> Self {
        Self {
            turns: 0,
            steps: 0,
            tokens_per_sec: 0.0,
            total_tokens_label: "0 tok".into(),
            cache_hit_percent: 0,
            context_used_percent: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub title: String,
    pub relative_time: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default = "Utc::now")]
    pub updated_at: DateTime<Utc>,
    pub mode: AccessMode,
    pub model_id: String,
    pub messages: Vec<Message>,
    pub trajectory: Vec<TrajectoryStep>,
    pub telemetry: TelemetryStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub root_path: String,
    pub expanded: bool,
    pub sessions: Vec<Session>,
}
