use crate::model::{ModelProvider, default_providers};
use crate::session::{
    AccessMode, ContentBlock, Message, MessageRole, Session, TelemetryStats, TrajectoryStep,
    Workspace,
};
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_permission: AccessMode,
    pub language: String,
    pub font_size_px: u8,
    pub work_details: String,
    pub collapse_work_details: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_permission: AccessMode::Standard,
            language: "English".into(),
            font_size_px: 14,
            work_details: "Standard".into(),
            collapse_work_details: "On completion".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAutomationTask {
    pub id: Uuid,
    pub title: String,
    pub schedule: String,
    pub prompt: String,
    pub status: String, // "enabled" | "paused" | "ended"
}

pub struct HarnessStore {
    root_dir: PathBuf,
}

impl HarnessStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
        }
    }

    pub fn workspaces_file(&self) -> PathBuf {
        self.root_dir.join("workspaces.json")
    }

    pub fn providers_file(&self) -> PathBuf {
        self.root_dir.join("providers.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root_dir.join("settings.json")
    }

    pub fn automations_file(&self) -> PathBuf {
        self.root_dir.join("automations.json")
    }

    pub fn load_settings(&self) -> AppSettings {
        let path = self.settings_file();
        if path.exists()
            && let Ok(data) = std::fs::read_to_string(&path)
            && let Ok(s) = serde_json::from_str::<AppSettings>(&data)
        {
            return s;
        }
        AppSettings::default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        std::fs::create_dir_all(&self.root_dir)?;
        std::fs::write(self.settings_file(), serde_json::to_string_pretty(settings)?)?;
        Ok(())
    }

    pub fn load_automations(&self) -> Vec<StoredAutomationTask> {
        let path = self.automations_file();
        if path.exists()
            && let Ok(data) = std::fs::read_to_string(&path)
            && let Ok(tasks) = serde_json::from_str::<Vec<StoredAutomationTask>>(&data)
        {
            return tasks;
        }
        vec![]
    }

    pub fn save_automations(&self, tasks: &[StoredAutomationTask]) -> Result<()> {
        std::fs::create_dir_all(&self.root_dir)?;
        std::fs::write(
            self.automations_file(),
            serde_json::to_string_pretty(tasks)?,
        )?;
        Ok(())
    }

    pub fn load_providers(&self) -> Vec<ModelProvider> {
        let path = self.providers_file();
        if path.exists()
            && let Ok(data) = std::fs::read_to_string(&path)
                && let Ok(providers) = serde_json::from_str::<Vec<ModelProvider>>(&data)
                    && !providers.is_empty() {
                        return providers;
                    }
        default_providers()
    }

    pub fn save_providers(&self, providers: &[ModelProvider]) -> Result<()> {
        std::fs::create_dir_all(&self.root_dir)?;
        let data = serde_json::to_string_pretty(providers)?;
        std::fs::write(self.providers_file(), data)?;
        Ok(())
    }

    pub fn load_or_seed(&self) -> Result<Vec<Workspace>> {
        let path = self.workspaces_file();
        if path.exists() {
            let data = std::fs::read_to_string(&path)?;
            if let Ok(workspaces) = serde_json::from_str::<Vec<Workspace>>(&data) {
                return Ok(workspaces);
            }
        }
        Ok(seed_demo_workspaces())
    }

    pub fn save(&self, workspaces: &[Workspace]) -> Result<()> {
        std::fs::create_dir_all(&self.root_dir)?;
        let data = serde_json::to_string_pretty(workspaces)?;
        std::fs::write(self.workspaces_file(), data)?;
        Ok(())
    }
}

pub fn seed_demo_workspaces() -> Vec<Workspace> {
    let ws_evolith = Uuid::new_v4();
    let ws_rsinfer = Uuid::new_v4();
    let ws_flashinfer = Uuid::new_v4();
    let ws_xlite = Uuid::new_v4();
    let ws_xrouter = Uuid::new_v4();
    let now = Utc::now();

    let demo_session = Session {
        id: Uuid::new_v4(),
        workspace_id: ws_evolith,
        title: "RSInfer (HKUST & Alibaba ...".into(),
        relative_time: "35min".into(),
        pinned: false,
        archived: false,
        updated_at: now,
        mode: AccessMode::Standard,
        model_id: "gemini-4-neon".into(),
        messages: vec![Message {
            id: Uuid::new_v4(),
            role: MessageRole::Assistant,
            blocks: vec![
                ContentBlock::Table {
                    headers: vec![
                        "维度".into(),
                        "传统推理引擎".into(),
                        "实验性原型".into(),
                        "RSInfer 原生".into(),
                    ],
                    rows: vec![
                        vec![
                            "改一行调度/算子反馈周期".into(),
                            "分钟级（重启进程 + 重载百 GB 权重）".into(),
                            "秒级（仅因模型很小，难以扩展到百 GB 多卡）".into(),
                            "亚秒级热替换".into(),
                        ],
                        vec![
                            "爆炸半径与失效追踪".into(),
                            "靠人脑经验，易静默失效".into(),
                            "靠人肉通读，隐式全局状态多".into(),
                            "静态契约边界".into(),
                        ],
                        vec![
                            "CUDA Graph 安全".into(),
                            "组件自管，换 kernel 易读旧图".into(),
                            "组件自管，无失效保护".into(),
                            "内核版本门控".into(),
                        ],
                        vec![
                            "多卡一致性".into(),
                            "靠重启同步".into(),
                            "多为单机简陋同步".into(),
                            "快照屏障同步".into(),
                        ],
                    ],
                },
                ContentBlock::Heading {
                    level: 3,
                    text: "最后补充两个必须清醒认识的物理边界".into(),
                },
                ContentBlock::Paragraph("RSI 原生推理引擎并不是魔法：".into()),
                ContentBlock::NumberedList(vec![
                    "它不追求“一切都能亚秒热替换”：.so 动态库卸载限制、多卡通信组规模变更（如增减 EP rank 数）、以及单卡触发粘性 CUDA 错误导致其余 rank 集体通信失步，都受物理与驱动层约束——优秀的 RSI 原生引擎会在该重启时诚实报 restart-required 或熔断重启，而不是硬凑不可靠的热补丁。".into(),
                    "热改负责“高通量探索”，冷启负责“高公信力裁决”：RSI 原生引擎解决的是“把每次试错从 20 分钟压到 5 秒”的内环瓶颈；而真正要闭环成自主进化系统，仍然需要 Evolith 这样的外环治理系统（独立冷启复验、统计门控、防作弊、谱系搜索）与它配合。".into(),
                ]),
            ],
            raw_markdown: "RSInfer architecture comparison".into(),
            usage_tokens: Some(310_000),
            elapsed_label: Some("02:11".into()),
            created_at: now,
        }],
        trajectory: vec![
            TrajectoryStep {
                step_index: 1,
                kind: "USER".into(),
                turn: 1,
                tool_name: "user".into(),
                summary: "对比 RSInfer 与传统推理引擎及 Evolith 的边界".into(),
                payload_json: "{\n  \"prompt\": \"对比 RSInfer 与传统推理引擎及 Evolith 的边界\"\n}".into(),
                result_preview: "Turn 1 started".into(),
                schema_desc: "User prompt input".into(),
                started_at: "2026-11-26 02:04:41.102".into(),
                status: "Completed".into(),
                duration_ms: 4,
                tokens: 120,
            },
            TrajectoryStep {
                step_index: 2,
                kind: "ASSISTANT".into(),
                turn: 1,
                tool_name: "assistant".into(),
                summary: "(tool call only)".into(),
                payload_json: "{\n  \"tool_calls\": [\"read\", \"glob\"]\n}".into(),
                result_preview: "Dispatched 2 tool calls".into(),
                schema_desc: "Assistant reasoning & tool dispatch".into(),
                started_at: "2026-11-26 02:04:42.450".into(),
                status: "Completed".into(),
                duration_ms: 610,
                tokens: 4_800,
            },
            TrajectoryStep {
                step_index: 3,
                kind: "TOOL".into(),
                turn: 1,
                tool_name: "read".into(),
                summary: "{\"file_path\":\"src/evolith/zstep/redteam.py\",\"limit\":110}  →  <path>/Users/xinference/github/evolith/src/evolith/zstep/redteam.py</path>".into(),
                payload_json: "{\n  \"file_path\": \"src/evolith/zstep/redteam.py\",\n  \"limit\": 110\n}".into(),
                result_preview: "<path>/Users/xinference/github/evolith/src/evolith/zstep/redteam.py</path>\n<type>file</type>\n<content>1: # Redteam gate verification...</content>".into(),
                schema_desc: "Read a UTF-8 text file and return line-numbered content.".into(),
                started_at: "2026-11-26 02:04:44.821".into(),
                status: "Completed".into(),
                duration_ms: 28,
                tokens: 18_400,
            },
            TrajectoryStep {
                step_index: 4,
                kind: "TOOL".into(),
                turn: 1,
                tool_name: "glob".into(),
                summary: "{\"pattern\":\"*.py\",\"path\":\"/Users/xinference/github/RSInfer/engine/core\"}  →  init.py, config.py, planner.py".into(),
                payload_json: "{\n  \"pattern\": \"*.py\",\n  \"path\": \"/Users/xinference/github/RSInfer/engine/core\"\n}".into(),
                result_preview: "/Users/xinference/github/RSInfer/engine/core/context/init.py\n/Users/xinference/github/RSInfer/engine/core/contracts/init.py".into(),
                schema_desc: "Find files matching a glob pattern inside a workspace directory.".into(),
                started_at: "2026-11-26 02:04:45.104".into(),
                status: "Completed".into(),
                duration_ms: 41,
                tokens: 6_200,
            },
            TrajectoryStep {
                step_index: 5,
                kind: "ASSISTANT".into(),
                turn: 2,
                tool_name: "assistant".into(),
                summary: "RSI 原生 (RSI-Native) 推理引擎的核心定义，并不是“在传统推理引擎里多留几个插件接口”...".into(),
                payload_json: "{\n  \"model\": \"gemini-4-neon\",\n  \"cache_hit\": \"76%\"\n}".into(),
                result_preview: "Generated comparison matrix & physical boundaries".into(),
                schema_desc: "Assistant final response".into(),
                started_at: "2026-11-26 02:04:47.330".into(),
                status: "Completed".into(),
                duration_ms: 1_840,
                tokens: 310_000,
            },
        ],
        telemetry: TelemetryStats {
            turns: 2,
            steps: 12,
            tokens_per_sec: 181.0,
            total_tokens_label: "1.2M tok".into(),
            cache_hit_percent: 76,
            context_used_percent: 15,
        },
    };

    vec![
        Workspace {
            id: ws_evolith,
            name: "evolith".into(),
            root_path: "~/github/evolith".into(),
            expanded: true,
            sessions: vec![demo_session],
        },
        Workspace {
            id: ws_rsinfer,
            name: "RSInfer".into(),
            root_path: "~/github/RSInfer".into(),
            expanded: true,
            sessions: vec![Session {
                id: Uuid::new_v4(),
                workspace_id: ws_rsinfer,
                title: "分析当前项目".into(),
                relative_time: "9h".into(),
                pinned: false,
                archived: false,
                updated_at: now - chrono::Duration::hours(9),
                mode: AccessMode::ReadOnly,
                model_id: "deepseek-reasoner".into(),
                messages: vec![],
                trajectory: vec![],
                telemetry: TelemetryStats::default(),
            }],
        },
        Workspace {
            id: ws_flashinfer,
            name: "flashinfer".into(),
            root_path: "~/github/flashinfer".into(),
            expanded: true,
            sessions: vec![Session {
                id: Uuid::new_v4(),
                workspace_id: ws_flashinfer,
                title: "Verification Check Request".into(),
                relative_time: "10h".into(),
                pinned: false,
                archived: false,
                updated_at: now - chrono::Duration::hours(10),
                mode: AccessMode::Standard,
                model_id: "claude-sonnet".into(),
                messages: vec![],
                trajectory: vec![],
                telemetry: TelemetryStats::default(),
            }],
        },
        Workspace {
            id: ws_xlite,
            name: "xlite".into(),
            root_path: "~/github/xlite".into(),
            expanded: true,
            sessions: vec![
                Session {
                    id: Uuid::new_v4(),
                    workspace_id: ws_xlite,
                    title: "Untitled".into(),
                    relative_time: "2mo".into(),
                    pinned: false,
                    archived: false,
                    updated_at: now - chrono::Duration::days(60),
                    mode: AccessMode::ReadOnly,
                    model_id: "deepseek-chat".into(),
                    messages: vec![],
                    trajectory: vec![],
                    telemetry: TelemetryStats::default(),
                },
                Session {
                    id: Uuid::new_v4(),
                    workspace_id: ws_xlite,
                    title: "Linux 机器构建 Docker 与 C...".into(),
                    relative_time: "2mo".into(),
                    pinned: false,
                    archived: false,
                    updated_at: now - chrono::Duration::days(62),
                    mode: AccessMode::Standard,
                    model_id: "deepseek-chat".into(),
                    messages: vec![],
                    trajectory: vec![],
                    telemetry: TelemetryStats::default(),
                },
            ],
        },
        Workspace {
            id: ws_xrouter,
            name: "xrouter".into(),
            root_path: "~/github/xrouter".into(),
            expanded: false,
            sessions: vec![],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_and_roundtrip_storage() {
        let dir = std::env::temp_dir().join(format!("open-harness-test-{}", Uuid::new_v4()));
        let store = HarnessStore::new(&dir);
        let workspaces = store.load_or_seed().unwrap();
        assert!(!workspaces.is_empty());
        store.save(&workspaces).unwrap();
        let loaded = store.load_or_seed().unwrap();
        assert_eq!(loaded.len(), workspaces.len());
        let _ = std::fs::remove_dir_all(dir);
    }
}
