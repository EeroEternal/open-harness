pub mod agent;
pub mod dsh_rpc;
pub mod markdown;
pub mod model;
pub mod search_index;
pub mod session;
pub mod storage;
pub mod stream;

pub use agent::{AgentEvent, execute_tool, spawn_agent_loop};

pub use dsh_rpc::{DshIncomingEvent, DshRpcClient, discover_dsh_binary};
pub use markdown::parse_markdown_blocks;
pub use model::{ModelConfig, ModelProvider, ProviderKind};
pub use search_index::SearchIndex;
pub use session::{
    AccessMode, ContentBlock, Message, MessageRole, Session, SessionTab, TelemetryStats,
    TrajectoryStep, Workspace,
};
pub use storage::{AppSettings, HarnessStore, StoredAutomationTask};
pub use stream::{ChatCompletionMessage, CompletionResult, LlmClient, StreamEvent};
