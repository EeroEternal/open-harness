use crate::chat_view::render_main_pane;
use crate::settings_modal::{SettingsTab, render_settings_modal};
use crate::sidebar::render_sidebar;
use crate::theme::{AppearanceMode, HarnessTheme};
use crate::trajectory::InspectorTab;
use chrono::Utc;
use gpui::{
    ClipboardItem, Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, ParentElement,
    Render, ScrollHandle, Styled, Window, deferred, div, prelude::*,
};
use open_harness_core::dsh_rpc::{ApprovalRequestParams, UserQuestionRequest};
use open_harness_core::model::default_models;
use open_harness_core::{
    AccessMode, ChatCompletionMessage, DshIncomingEvent, DshRpcClient, HarnessStore, LlmClient,
    Message, MessageRole, ModelConfig, ModelProvider, Session, SessionTab, TelemetryStats,
    TrajectoryStep, Workspace, discover_dsh_binary, parse_markdown_blocks,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSection {
    Session,
    Plugins,
    Automation,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceGroupBy {
    Workspace,
    InOneList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceOrderBy {
    Manual,
    LastUpdated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFilter {
    HideArchived,
    All,
    ArchivedOnly,
}

#[derive(Clone)]
pub struct PendingApproval {
    pub rpc_id: serde_json::Value,
    pub params: ApprovalRequestParams,
}

#[derive(Clone)]
pub struct PendingUserQuestion {
    pub rpc_id: serde_json::Value,
    pub params: UserQuestionRequest,
}

pub struct HarnessApp {
    pub store: HarnessStore,
    pub workspaces: Vec<Workspace>,
    pub active_workspace_id: Uuid,
    pub active_session_id: Uuid,
    pub active_section: ActiveSection,
    pub active_tab: SessionTab,
    pub sidebar_visible: bool,
    pub search_open: bool,
    pub search_query: String,
    pub show_all_sessions: HashSet<Uuid>,
    pub models: Vec<ModelConfig>,
    pub providers: Vec<ModelProvider>,
    pub composer_text: String,
    pub cursor_pos: usize,
    pub model_dropdown_open: bool,
    pub mode_dropdown_open: bool,
    pub user_menu_open: bool,
    pub ws_filter_menu_open: bool,
    pub ws_context_menu_id: Option<Uuid>,
    pub ws_group_by: WorkspaceGroupBy,
    pub ws_order_by: WorkspaceOrderBy,
    pub ws_archive_filter: ArchiveFilter,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub appearance: AppearanceMode,
    pub agent_teamwork_enabled: bool,
    pub selected_trajectory_step: Option<usize>,
    pub inspector_tab: InspectorTab,
    pub focus_handle: FocusHandle,
    pub chat_scroll_handle: ScrollHandle,
    pub theme: HarnessTheme,
    pub runtime: Arc<tokio::runtime::Runtime>,
    pub dsh_client: Option<Arc<DshRpcClient>>,
    pub dsh_status: String,
    pub pending_approval: Option<PendingApproval>,
    pub pending_question: Option<PendingUserQuestion>,
    pub feedback: HashMap<Uuid, i8>,
    pub copied_msg_id: Option<Uuid>,
    pub cursor_visible: bool,
    pub renaming_session_id: Option<Uuid>,
    pub rename_buffer: String,
    pub editing_provider_id: Option<String>,
    pub provider_key_buffer: String,
    pub is_generating: bool,
}

impl HarnessApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let data_dir = std::env::var("HOME")
            .map(|h| std::path::PathBuf::from(h).join(".open-harness"))
            .unwrap_or_else(|_| std::path::PathBuf::from(".open-harness"));
        let store = HarnessStore::new(data_dir);
        let workspaces = store.load_or_seed().unwrap_or_default();
        let providers = store.load_providers();

        let active_workspace_id = workspaces.first().map(|w| w.id).unwrap_or_else(Uuid::new_v4);
        let active_session_id = workspaces
            .first()
            .and_then(|w| w.sessions.first())
            .map(|s| s.id)
            .unwrap_or_else(Uuid::new_v4);

        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime"),
        );

        let app = Self {
            store,
            workspaces,
            active_workspace_id,
            active_session_id,
            active_section: ActiveSection::Session,
            active_tab: SessionTab::Chat,
            sidebar_visible: true,
            search_open: false,
            search_query: String::new(),
            show_all_sessions: HashSet::new(),
            models: default_models(),
            providers,
            composer_text: String::new(),
            cursor_pos: 0,
            model_dropdown_open: false,
            mode_dropdown_open: false,
            user_menu_open: false,
            ws_filter_menu_open: false,
            ws_context_menu_id: None,
            ws_group_by: WorkspaceGroupBy::Workspace,
            ws_order_by: WorkspaceOrderBy::LastUpdated,
            ws_archive_filter: ArchiveFilter::HideArchived,
            settings_open: false,
            settings_tab: SettingsTab::General,
            appearance: AppearanceMode::Light,
            agent_teamwork_enabled: false,
            selected_trajectory_step: Some(3),
            inspector_tab: InspectorTab::Summary,
            focus_handle: cx.focus_handle(),
            chat_scroll_handle: ScrollHandle::new(),
            theme: HarnessTheme::light(),
            runtime: runtime.clone(),
            dsh_client: None,
            dsh_status: if discover_dsh_binary().is_some() {
                "dsh connecting...".into()
            } else {
                "Direct LLM".into()
            },
            pending_approval: None,
            pending_question: None,
            feedback: HashMap::new(),
            copied_msg_id: None,
            cursor_visible: true,
            renaming_session_id: None,
            rename_buffer: String::new(),
            editing_provider_id: None,
            provider_key_buffer: String::new(),
            is_generating: false,
        };

        // Blinking input cursor (530ms interval)
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(530))
                    .await;
                let alive = this.update(cx, |app, cx| {
                    app.cursor_visible = !app.cursor_visible;
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        if let Some(dsh_bin) = discover_dsh_binary() {
            let cwd = std::env::current_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| ".".into());
            cx.spawn(async move |this, cx| {
                let spawned = runtime
                    .spawn(async move {
                        DshRpcClient::spawn(&dsh_bin, &cwd, "deepseek", "deepseek-chat").await
                    })
                    .await;
                if let Ok(Ok((client, mut rx))) = spawned {
                    let client = Arc::new(client);
                    let _ = this.update(cx, |app, cx| {
                        app.dsh_client = Some(client.clone());
                        app.dsh_status = "dsh runtime".into();
                        cx.notify();
                    });

                    while let Some(ev) = rx.recv().await {
                        let _ = this.update(cx, |app, cx| {
                            app.handle_dsh_event(ev);
                            cx.notify();
                        });
                    }
                } else {
                    let _ = this.update(cx, |app, cx| {
                        app.dsh_status = "Direct LLM".into();
                        cx.notify();
                    });
                }
            })
            .detach();
        }

        app
    }

    pub fn set_appearance(&mut self, mode: AppearanceMode) {
        self.appearance = mode;
        self.theme = match mode {
            AppearanceMode::Dark => HarnessTheme::dark(),
            AppearanceMode::Light | AppearanceMode::System => HarnessTheme::light(),
        };
    }

    pub fn open_config_file(&self) {
        let path = self.store.workspaces_file();
        let _ = std::process::Command::new("open").arg(path).spawn();
    }

    pub fn reveal_workspace_in_finder(&self, ws_id: Uuid) {
        if let Some(ws) = self.workspaces.iter().find(|w| w.id == ws_id) {
            let expanded = if let Some(rest) = ws.root_path.strip_prefix("~/") {
                std::env::var("HOME")
                    .map(|h| format!("{}/{}", h, rest))
                    .unwrap_or_else(|_| ws.root_path.clone())
            } else {
                ws.root_path.clone()
            };
            let _ = std::process::Command::new("open").arg(expanded).spawn();
        }
    }

    pub fn active_workspace(&self) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == self.active_workspace_id)
    }

    pub fn active_session(&self) -> Option<&Session> {
        self.workspaces
            .iter()
            .find(|w| w.id == self.active_workspace_id)
            .and_then(|w| w.sessions.iter().find(|s| s.id == self.active_session_id))
    }

    pub fn active_session_mut(&mut self) -> Option<&mut Session> {
        let ws_id = self.active_workspace_id;
        let sess_id = self.active_session_id;
        self.workspaces
            .iter_mut()
            .find(|w| w.id == ws_id)
            .and_then(|w| w.sessions.iter_mut().find(|s| s.id == sess_id))
    }

    pub fn toggle_workspace(&mut self, ws_id: Uuid) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            ws.expanded = !ws.expanded;
        }
    }

    pub fn select_session(&mut self, ws_id: Uuid, sess_id: Uuid) {
        self.active_workspace_id = ws_id;
        self.active_session_id = sess_id;
        self.active_section = ActiveSection::Session;
        self.close_popovers();

        if let Some(client) = self.dsh_client.clone() {
            if let Some(ws) = self.workspaces.iter().find(|w| w.id == ws_id) {
                let path = ws.root_path.clone();
                let sid = sess_id.to_string();
                self.runtime.spawn(async move {
                    let _ = client.set_working_directory(&sid, &path).await;
                });
            }
        }
    }

    pub fn create_new_session(&mut self) {
        let ws_id = self.active_workspace_id;
        self.create_session_in_workspace(ws_id);
    }

    pub fn start_edit_provider(&mut self, provider_id: String) {
        let existing = self
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .and_then(|p| p.api_key.clone())
            .unwrap_or_default();
        self.editing_provider_id = Some(provider_id);
        self.provider_key_buffer = existing;
    }

    pub fn save_editing_provider(&mut self) {
        let Some(pid) = self.editing_provider_id.take() else {
            return;
        };
        let key = self.provider_key_buffer.trim().to_string();
        self.provider_key_buffer.clear();
        if let Some(p) = self.providers.iter_mut().find(|p| p.id == pid) {
            p.api_key = if key.is_empty() { None } else { Some(key) };
        }
        let _ = self.store.save_providers(&self.providers);
    }

    pub fn create_session_in_workspace(&mut self, ws_id: Uuid) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            let new_sess = Session {
                id: Uuid::new_v4(),
                workspace_id: ws_id,
                title: "New Session".into(),
                relative_time: "now".into(),
                pinned: false,
                archived: false,
                updated_at: Utc::now(),
                mode: AccessMode::Standard,
                model_id: "gemini-4-hydrogen".into(),
                messages: vec![],
                trajectory: vec![],
                telemetry: TelemetryStats::default(),
            };
            self.active_workspace_id = ws_id;
            self.active_session_id = new_sess.id;
            self.active_section = ActiveSection::Session;
            ws.expanded = true;
            ws.sessions.insert(0, new_sess);
            let _ = self.store.save(&self.workspaces);
        }
    }

    pub fn add_workspace(&mut self, name: String, root_path: String) {
        let ws_id = Uuid::new_v4();
        let sess_id = Uuid::new_v4();
        let ws = Workspace {
            id: ws_id,
            name,
            root_path,
            expanded: true,
            sessions: vec![Session {
                id: sess_id,
                workspace_id: ws_id,
                title: "New Session".into(),
                relative_time: "now".into(),
                pinned: false,
                archived: false,
                updated_at: Utc::now(),
                mode: AccessMode::Standard,
                model_id: "deepseek-reasoner".into(),
                messages: vec![],
                trajectory: vec![],
                telemetry: TelemetryStats::default(),
            }],
        };
        self.active_workspace_id = ws_id;
        self.active_session_id = sess_id;
        self.active_section = ActiveSection::Session;
        self.workspaces.insert(0, ws);
        let _ = self.store.save(&self.workspaces);
    }

    pub fn toggle_pin_session(&mut self, ws_id: Uuid, sess_id: Uuid) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            if let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == sess_id) {
                sess.pinned = !sess.pinned;
            }
        }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn archive_or_delete_session(&mut self, ws_id: Uuid, sess_id: Uuid) {
        let mut was_archived = false;
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            if let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == sess_id) {
                if sess.archived {
                    was_archived = true;
                } else {
                    sess.archived = true;
                }
            }
            if was_archived {
                ws.sessions.retain(|s| s.id != sess_id);
            }
        }
        if self.active_session_id == sess_id {
            if let Some((next_ws, next_sess)) = self
                .workspaces
                .iter()
                .find(|w| w.id == ws_id)
                .and_then(|w| w.sessions.iter().find(|s| !s.archived).map(|s| (w.id, s.id)))
                .or_else(|| {
                    self.workspaces.iter().find_map(|w| {
                        w.sessions.iter().find(|s| !s.archived).map(|s| (w.id, s.id))
                    })
                })
            {
                self.active_workspace_id = next_ws;
                self.active_session_id = next_sess;
            } else {
                self.create_new_session();
            }
        }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn delete_workspace(&mut self, ws_id: Uuid) {
        if self.workspaces.len() <= 1 {
            return;
        }
        self.workspaces.retain(|w| w.id != ws_id);
        self.ws_context_menu_id = None;
        if self.active_workspace_id == ws_id {
            if let Some(first_ws) = self.workspaces.first() {
                self.active_workspace_id = first_ws.id;
                if let Some(first_sess) = first_ws.sessions.first() {
                    self.active_session_id = first_sess.id;
                } else {
                    self.create_new_session();
                }
            }
        }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn start_rename_session(&mut self, sess_id: Uuid, current_title: String) {
        self.renaming_session_id = Some(sess_id);
        self.rename_buffer = current_title;
    }

    pub fn commit_rename_session(&mut self) {
        let Some(sess_id) = self.renaming_session_id.take() else {
            return;
        };
        let new_title = self.rename_buffer.trim().to_string();
        self.rename_buffer.clear();
        if new_title.is_empty() {
            return;
        }
        for ws in &mut self.workspaces {
            if let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == sess_id) {
                sess.title = new_title;
                break;
            }
        }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn set_active_mode(&mut self, mode: AccessMode) {
        if let Some(sess) = self.active_session_mut() {
            sess.mode = mode;
        }
        let _ = self.store.save(&self.workspaces);

        if let Some(client) = self.dsh_client.clone() {
            let sid = self.active_session_id.to_string();
            let preset = match mode {
                AccessMode::ReadOnly => "read-only",
                AccessMode::Standard => "standard",
                AccessMode::FullAccess => "full-access",
            };
            self.runtime.spawn(async move {
                let _ = client.resume_session(&sid, preset).await;
            });
        }
    }

    pub fn close_popovers(&mut self) {
        self.model_dropdown_open = false;
        self.mode_dropdown_open = false;
        self.user_menu_open = false;
        self.ws_filter_menu_open = false;
        self.ws_context_menu_id = None;
    }

    pub fn insert_composer_str(&mut self, s: &str) {
        let pos = self.cursor_pos.min(self.composer_text.len());
        self.composer_text.insert_str(pos, s);
        self.cursor_pos = pos + s.len();
        self.cursor_visible = true;
    }

    pub fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut p = idx.min(self.composer_text.len()) - 1;
        while p > 0 && !self.composer_text.is_char_boundary(p) {
            p -= 1;
        }
        p
    }

    pub fn next_char_boundary(&self, idx: usize) -> usize {
        let len = self.composer_text.len();
        if idx >= len {
            return len;
        }
        let mut p = idx + 1;
        while p < len && !self.composer_text.is_char_boundary(p) {
            p += 1;
        }
        p
    }

    pub fn select_model(&mut self, model_id: String) {
        if let Some(sess) = self.active_session_mut() {
            sess.model_id = model_id;
        }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn copy_message(&mut self, msg_id: Uuid, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied_msg_id = Some(msg_id);
        cx.notify();
    }

    pub fn toggle_feedback(&mut self, msg_id: Uuid, vote: i8, cx: &mut Context<Self>) {
        let cur = self.feedback.get(&msg_id).copied().unwrap_or(0);
        if cur == vote {
            self.feedback.remove(&msg_id);
        } else {
            self.feedback.insert(msg_id, vote);
        }
        cx.notify();
    }

    pub fn fork_session_at(&mut self, msg_id: Uuid, cx: &mut Context<Self>) {
        let ws_id = self.active_workspace_id;
        let cur_sess_id = self.active_session_id;
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            if let Some(orig) = ws.sessions.iter().find(|s| s.id == cur_sess_id).cloned() {
                let mut forked_msgs = Vec::new();
                for m in orig.messages {
                    let is_target = m.id == msg_id;
                    forked_msgs.push(m);
                    if is_target {
                        break;
                    }
                }
                let new_id = Uuid::new_v4();
                let forked = Session {
                    id: new_id,
                    workspace_id: ws_id,
                    title: format!("Fork: {}", orig.title),
                    relative_time: "now".into(),
                    pinned: false,
                    archived: false,
                    updated_at: Utc::now(),
                    mode: orig.mode,
                    model_id: orig.model_id,
                    messages: forked_msgs,
                    trajectory: orig.trajectory,
                    telemetry: orig.telemetry,
                };
                self.active_session_id = new_id;
                ws.sessions.insert(0, forked);
                let _ = self.store.save(&self.workspaces);
            }
        }
        cx.notify();
    }

    pub fn handle_dsh_event(&mut self, event: DshIncomingEvent) {
        match event {
            DshIncomingEvent::SessionStatus { status, .. } => {
                self.dsh_status = format!("dsh ({})", status);
            }
            DshIncomingEvent::SessionEvent { event, .. } => {
                if let Some(tool_name) = event.get("toolName").and_then(|v| v.as_str()) {
                    if let Some(sess) = self.active_session_mut() {
                        let idx = sess.trajectory.len() + 1;
                        let turn = sess.telemetry.turns.max(1);
                        sess.trajectory.push(TrajectoryStep {
                            step_index: idx,
                            kind: "TOOL".into(),
                            turn,
                            tool_name: tool_name.to_string(),
                            summary: event
                                .get("summary")
                                .and_then(|v| v.as_str())
                                .unwrap_or("tool execution")
                                .to_string(),
                            payload_json: serde_json::to_string_pretty(&event).unwrap_or_default(),
                            result_preview: event
                                .get("result")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Completed")
                                .to_string(),
                            schema_desc: format!("dsh tool `{}`", tool_name),
                            started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                            status: "Completed".into(),
                            duration_ms: event
                                .get("durationMs")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                            tokens: event.get("tokens").and_then(|v| v.as_u64()).unwrap_or(0),
                        });
                        sess.telemetry.steps += 1;
                    }
                }
            }
            DshIncomingEvent::QueryCompleted { final_response, .. } => {
                if !final_response.is_empty() {
                    if let Some(sess) = self.active_session_mut() {
                        let est_tok = ((final_response.len() / 3) as u64).max(120);
                        sess.messages.push(Message {
                            id: Uuid::new_v4(),
                            role: MessageRole::Assistant,
                            blocks: parse_markdown_blocks(&final_response),
                            raw_markdown: final_response.clone(),
                            usage_tokens: Some(est_tok),
                            elapsed_label: Some("00:02".into()),
                            created_at: Utc::now(),
                        });
                        sess.updated_at = Utc::now();
                        sess.relative_time = "now".into();
                        let idx = sess.trajectory.len() + 1;
                        let turn = sess.telemetry.turns.max(1);
                        sess.trajectory.push(TrajectoryStep {
                            step_index: idx,
                            kind: "ASSISTANT".into(),
                            turn,
                            tool_name: "assistant".into(),
                            summary: final_response.chars().take(120).collect(),
                            payload_json: "{}".into(),
                            result_preview: final_response,
                            schema_desc: "Assistant response".into(),
                            started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                            status: "Completed".into(),
                            duration_ms: 820,
                            tokens: est_tok,
                        });
                        update_telemetry(sess, est_tok, 820);
                    }
                    let _ = self.store.save(&self.workspaces);
                }
            }
            DshIncomingEvent::ApprovalRequest { rpc_id, params } => {
                self.pending_approval = Some(PendingApproval { rpc_id, params });
            }
            DshIncomingEvent::UserQuestionRequest { rpc_id, params } => {
                self.pending_question = Some(PendingUserQuestion { rpc_id, params });
            }
            DshIncomingEvent::UserQuestionCancelled { .. } => {
                self.pending_question = None;
            }
            DshIncomingEvent::Exited(_) => {
                self.dsh_client = None;
                self.dsh_status = "Direct LLM".into();
            }
            _ => {}
        }
    }

    pub fn resolve_approval(&mut self, outcome: &'static str, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_approval.take() else {
            return;
        };
        if let Some(client) = self.dsh_client.clone() {
            self.runtime.spawn(async move {
                let _ = client.respond_approval(pending.rpc_id, outcome).await;
            });
        }
        cx.notify();
    }

    pub fn resolve_question(&mut self, answer: Option<String>, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_question.take() else {
            return;
        };
        if let Some(client) = self.dsh_client.clone() {
            let payload = match answer {
                Some(ans) => serde_json::json!({ "answers": { "0": ans } }),
                None => serde_json::json!({ "cancelled": true }),
            };
            self.runtime.spawn(async move {
                let _ = client.respond_user_question(pending.rpc_id, payload).await;
            });
        }
        cx.notify();
    }

    pub fn submit_composer(&mut self, cx: &mut Context<Self>) {
        let prompt = self.composer_text.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        self.composer_text.clear();
        self.cursor_pos = 0;
        self.close_popovers();

        if prompt == "/clear" {
            if let Some(sess) = self.active_session_mut() {
                sess.messages.clear();
                sess.trajectory.clear();
                sess.telemetry = TelemetryStats::default();
            }
            let _ = self.store.save(&self.workspaces);
            cx.notify();
            return;
        }

        let (sess_model_id, history) = {
            let Some(sess) = self.active_session_mut() else {
                return;
            };
            if sess.title == "New Session" {
                let short: String = prompt.chars().take(28).collect();
                sess.title = if prompt.chars().count() > 28 {
                    format!("{}...", short)
                } else {
                    short
                };
            }
            sess.updated_at = Utc::now();
            sess.relative_time = "now".into();
            sess.messages.push(Message {
                id: Uuid::new_v4(),
                role: MessageRole::User,
                blocks: parse_markdown_blocks(&prompt),
                raw_markdown: prompt.clone(),
                usage_tokens: None,
                elapsed_label: None,
                created_at: Utc::now(),
            });
            sess.telemetry.turns += 1;
            let turn = sess.telemetry.turns;
            let idx = sess.trajectory.len() + 1;
            sess.trajectory.push(TrajectoryStep {
                step_index: idx,
                kind: "USER".into(),
                turn,
                tool_name: "user".into(),
                summary: prompt.clone(),
                payload_json: serde_json::json!({ "prompt": prompt }).to_string(),
                result_preview: "User turn submitted".into(),
                schema_desc: "User message".into(),
                started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                status: "Completed".into(),
                duration_ms: 1,
                tokens: ((prompt.len() / 3) as u64).max(10),
            });

            let history: Vec<ChatCompletionMessage> = sess
                .messages
                .iter()
                .map(|m| ChatCompletionMessage {
                    role: match m.role {
                        MessageRole::User => "user".into(),
                        MessageRole::Assistant => "assistant".into(),
                        MessageRole::System => "system".into(),
                    },
                    content: m.raw_markdown.clone(),
                })
                .collect();

            (sess.model_id.clone(), history)
        };

        let model_cfg = self
            .models
            .iter()
            .find(|m| m.id == sess_model_id)
            .cloned()
            .unwrap_or_else(|| self.models[0].clone());
        let provider_cfg = self
            .providers
            .iter()
            .find(|p| p.id == model_cfg.provider_id)
            .cloned()
            .unwrap_or_else(|| self.providers[0].clone());

        let target_ws = self.active_workspace_id;
        let target_sess = self.active_session_id;
        let rt = self.runtime.clone();
        let dsh = self.dsh_client.clone();
        cx.notify();

        if let Some(dsh_client) = dsh {
            let sid = target_sess.to_string();
            rt.spawn(async move {
                let _ = dsh_client.query(&sid, &prompt).await;
            });
            return;
        }

        let started = std::time::Instant::now();
        let ctx_window = model_cfg.context_window;
        self.is_generating = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let reply = rt
                .spawn(async move {
                    let client = LlmClient::new();
                    client.complete(&provider_cfg, &model_cfg, history).await
                })
                .await
                .unwrap_or_else(|e| Err(anyhow::anyhow!(e)));

            let elapsed_ms = started.elapsed().as_millis().max(1) as u64;

            let _ = this.update(cx, |app, cx| {
                app.is_generating = false;
                if let Some(ws) = app.workspaces.iter_mut().find(|w| w.id == target_ws) {
                    if let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == target_sess) {
                        let (text, comp_tok, total_tok, cached_tok, prompt_tok) = match reply {
                            Ok(res) => (
                                res.content,
                                res.completion_tokens,
                                res.total_tokens,
                                res.cached_tokens,
                                res.prompt_tokens,
                            ),
                            Err(err) => (format!("Error: {}", err), 0, 0, 0, 0),
                        };
                        sess.messages.push(Message {
                            id: Uuid::new_v4(),
                            role: MessageRole::Assistant,
                            blocks: parse_markdown_blocks(&text),
                            raw_markdown: text.clone(),
                            usage_tokens: Some(total_tok),
                            elapsed_label: Some(format!(
                                "{:02}:{:02}",
                                (elapsed_ms / 1000) / 60,
                                (elapsed_ms / 1000) % 60
                            )),
                            created_at: Utc::now(),
                        });
                        let idx = sess.trajectory.len() + 1;
                        let turn = sess.telemetry.turns.max(1);
                        sess.trajectory.push(TrajectoryStep {
                            step_index: idx,
                            kind: "ASSISTANT".into(),
                            turn,
                            tool_name: "assistant".into(),
                            summary: text.chars().take(120).collect(),
                            payload_json: serde_json::json!({
                                "prompt_tokens": prompt_tok,
                                "completion_tokens": comp_tok,
                                "cached_tokens": cached_tok,
                            })
                            .to_string(),
                            result_preview: text,
                            schema_desc: "Direct LLM response".into(),
                            started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                            status: "Completed".into(),
                            duration_ms: elapsed_ms,
                            tokens: total_tok,
                        });
                        update_telemetry_exact(
                            sess,
                            prompt_tok,
                            comp_tok,
                            total_tok,
                            cached_tok,
                            elapsed_ms,
                            ctx_window,
                        );
                    }
                }
                let _ = app.store.save(&app.workspaces);
                cx.notify();
            });
        })
        .detach();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        // Cmd+, opens Settings modal
        if key == "," && (mods.platform || mods.control) {
            self.settings_open = !self.settings_open;
            self.close_popovers();
            cx.notify();
            return;
        }

        if self.settings_open {
            if self.editing_provider_id.is_some() {
                if key == "v" && (mods.platform || mods.control) {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            self.provider_key_buffer.push_str(text.trim());
                            cx.notify();
                        }
                    }
                    return;
                }
                if key == "enter" {
                    self.save_editing_provider();
                    cx.notify();
                    return;
                }
                if key == "backspace" {
                    self.provider_key_buffer.pop();
                    cx.notify();
                    return;
                }
                if key == "escape" {
                    self.editing_provider_id = None;
                    self.provider_key_buffer.clear();
                    cx.notify();
                    return;
                }
                if let Some(ch) = &event.keystroke.key_char {
                    if !mods.platform && !mods.control {
                        self.provider_key_buffer.push_str(ch);
                        cx.notify();
                    }
                }
                return;
            }
            if key == "escape" {
                self.settings_open = false;
                cx.notify();
            }
            return;
        }

        // Cmd+V / Ctrl+V Paste
        if key == "v" && (mods.platform || mods.control) {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    if self.renaming_session_id.is_some() {
                        self.rename_buffer.push_str(&text);
                    } else if self.search_open {
                        self.search_query.push_str(&text);
                    } else {
                        self.insert_composer_str(&text);
                    }
                    cx.notify();
                }
            }
            return;
        }

        if key == "backspace" && (mods.platform || mods.control) {
            if self.renaming_session_id.is_some() {
                self.rename_buffer.clear();
            } else if self.search_open {
                self.search_query.clear();
            } else {
                self.composer_text.clear();
                self.cursor_pos = 0;
                self.cursor_visible = true;
            }
            cx.notify();
            return;
        }

        if self.renaming_session_id.is_none() && !self.search_open {
            match key {
                "left" => {
                    self.cursor_pos = self.prev_char_boundary(self.cursor_pos);
                    self.cursor_visible = true;
                    cx.notify();
                    return;
                }
                "right" => {
                    self.cursor_pos = self.next_char_boundary(self.cursor_pos);
                    self.cursor_visible = true;
                    cx.notify();
                    return;
                }
                "home" => {
                    self.cursor_pos = 0;
                    self.cursor_visible = true;
                    cx.notify();
                    return;
                }
                "end" => {
                    self.cursor_pos = self.composer_text.len();
                    self.cursor_visible = true;
                    cx.notify();
                    return;
                }
                "delete" => {
                    let pos = self.cursor_pos.min(self.composer_text.len());
                    if pos < self.composer_text.len() {
                        let next = self.next_char_boundary(pos);
                        self.composer_text.drain(pos..next);
                        self.cursor_visible = true;
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }

        if key == "enter" {
            if self.renaming_session_id.is_some() {
                self.commit_rename_session();
                cx.notify();
            } else if mods.shift {
                self.insert_composer_str("\n");
                cx.notify();
            } else if !self.search_open {
                self.submit_composer(cx);
            }
            return;
        }
        if key == "backspace" {
            if self.renaming_session_id.is_some() {
                self.rename_buffer.pop();
            } else if self.search_open {
                self.search_query.pop();
            } else {
                let pos = self.cursor_pos.min(self.composer_text.len());
                if pos > 0 {
                    let prev = self.prev_char_boundary(pos);
                    self.composer_text.drain(prev..pos);
                    self.cursor_pos = prev;
                    self.cursor_visible = true;
                }
            }
            cx.notify();
            return;
        }
        if key == "escape" {
            self.close_popovers();
            self.search_open = false;
            self.search_query.clear();
            self.renaming_session_id = None;
            self.rename_buffer.clear();
            cx.notify();
            return;
        }
        if let Some(ch) = &event.keystroke.key_char {
            if !mods.platform && !mods.control {
                if self.renaming_session_id.is_some() {
                    self.rename_buffer.push_str(ch);
                } else if self.search_open {
                    self.search_query.push_str(ch);
                } else {
                    self.insert_composer_str(ch);
                }
                cx.notify();
            }
        }
    }
}

fn update_telemetry(sess: &mut Session, new_tokens: u64, elapsed_ms: u64) {
    update_telemetry_exact(sess, 0, new_tokens, new_tokens, 0, elapsed_ms, 128_000);
}

fn update_telemetry_exact(
    sess: &mut Session,
    prompt_tok: u64,
    comp_tok: u64,
    total_tok: u64,
    cached_tok: u64,
    elapsed_ms: u64,
    context_window: u64,
) {
    sess.telemetry.steps += 1;
    let cum_tok: u64 = sess
        .messages
        .iter()
        .map(|m| m.usage_tokens.unwrap_or(0))
        .sum::<u64>()
        .max(total_tok);
    let secs = (elapsed_ms as f32 / 1000.0).max(0.05);
    sess.telemetry.tokens_per_sec = (comp_tok.max(1) as f32) / secs;
    sess.telemetry.total_tokens_label = if cum_tok >= 1_000_000 {
        format!("{:.1}M tok", cum_tok as f64 / 1_000_000.0)
    } else if cum_tok >= 1_000 {
        format!("{:.1}K tok", cum_tok as f64 / 1_000.0)
    } else {
        format!("{} tok", cum_tok)
    };
    sess.telemetry.cache_hit_percent = if prompt_tok > 0 {
        ((cached_tok * 100) / prompt_tok).min(100) as u8
    } else {
        0
    };
    sess.telemetry.context_used_percent =
        ((total_tok * 100) / context_window.max(1)).clamp(0, 100) as u8;
}

impl Focusable for HarnessApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for HarnessApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme.clone();
        let session = self.active_session().cloned();

        div()
            .id("harness-root")
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.model_dropdown_open
                        || this.mode_dropdown_open
                        || this.user_menu_open
                        || this.ws_filter_menu_open
                        || this.ws_context_menu_id.is_some()
                    {
                        this.close_popovers();
                        cx.notify();
                    }
                }),
            )
            .size_full()
            .overflow_hidden()
            .flex()
            .bg(theme.main_bg)
            .text_color(theme.text_primary)
            .when(self.sidebar_visible, |root| {
                root.child(render_sidebar(self, &theme, cx))
            })
            .when_some(session, |root, sess| {
                root.child(render_main_pane(self, &sess, &theme, cx))
            })
            .when(self.settings_open, |root| {
                root.child(deferred(render_settings_modal(self, &theme, cx)).with_priority(100))
            })
    }
}
