use crate::chat_view::render_main_pane;
use crate::overlay::{ActiveOverlay, InputFocus};
use crate::right_panel::{RightPanelMode, render_right_panel};
use crate::settings_modal::{SettingsTab, render_settings_modal};
use crate::sidebar::render_sidebar;
use crate::theme::{AppearanceMode, HarnessTheme};
use crate::trajectory::InspectorTab;
use chrono::Utc;
use gpui::{
    ClipboardItem, Context, FocusHandle, Focusable, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, deferred, div, prelude::*, px,
};
use open_harness_core::dsh_rpc::{ApprovalRequestParams, UserQuestionRequest};
use open_harness_core::model::default_models;
use open_harness_core::{
    AccessMode, AppSettings, DshRpcClient, HarnessStore, ModelConfig, ModelProvider, SearchIndex,
    Session, SessionTab, TelemetryStats, Workspace, discover_dsh_binary,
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
pub enum AutomationTab {
    Enabled,
    Paused,
    Ended,
    All,
}

#[derive(Debug, Clone)]
pub struct AutomationTask {
    pub id: Uuid,
    pub title: String,
    pub schedule: String,
    pub prompt: String,
    pub status: AutomationTab,
}

#[derive(Debug, Clone)]
pub struct AttachedFile {
    pub name: String,
    pub path: String,
    pub preview: String,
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
    pub search_index: Option<SearchIndex>,
    pub workspaces: Vec<Workspace>,
    pub active_workspace_id: Uuid,
    pub active_session_id: Uuid,
    pub active_section: ActiveSection,
    pub active_tab: SessionTab,
    pub sidebar_visible: bool,
    pub overlay: ActiveOverlay,
    pub input_focus: InputFocus,
    pub search_query: String,
    pub show_all_sessions: HashSet<Uuid>,
    pub models: Vec<ModelConfig>,
    pub providers: Vec<ModelProvider>,
    pub composer_text: String,
    pub cursor_pos: usize,
    pub session_drafts: HashMap<Uuid, String>,
    pub ws_group_by: WorkspaceGroupBy,
    pub ws_order_by: WorkspaceOrderBy,
    pub ws_archive_filter: ArchiveFilter,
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
    pub rename_buffer: String,
    pub provider_key_buffer: String,
    pub is_generating: bool,
    pub right_panel_open: bool,
    pub right_panel_fullscreen: bool,
    pub right_panel_mode: RightPanelMode,
    pub right_panel_files: Vec<(String, bool)>,
    pub right_panel_subdir: std::path::PathBuf,
    pub right_panel_preview: Option<(String, String)>,
    pub right_panel_terminal_log: String,
    pub terminal_input: String,
    pub attached_files: Vec<AttachedFile>,
    pub plan_mode: bool,
    pub session_goal: Option<String>,
    pub status_toast: Option<String>,
    pub trajectory_query: String,
    pub traj_sort_duration: bool,
    pub traj_show_turns: bool,
    pub traj_show_calls: bool,
    pub traj_show_subcalls: bool,
    pub settings: AppSettings,
    pub automation_tab: AutomationTab,
    pub automation_tasks: Vec<AutomationTask>,
}

impl HarnessApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let data_dir = std::env::var("HOME")
            .map(|h| std::path::PathBuf::from(h).join(".open-harness"))
            .unwrap_or_else(|_| std::path::PathBuf::from(".open-harness"));
        let store = HarnessStore::new(&data_dir);
        let workspaces = store.load_or_seed().unwrap_or_default();
        let providers = store.load_providers();
        let settings = store.load_settings();
        let automation_tasks: Vec<AutomationTask> = store
            .load_automations()
            .into_iter()
            .map(|t| AutomationTask {
                id: t.id,
                title: t.title,
                schedule: t.schedule,
                prompt: t.prompt,
                status: match t.status.as_str() {
                    "paused" => AutomationTab::Paused,
                    "ended" => AutomationTab::Ended,
                    _ => AutomationTab::Enabled,
                },
            })
            .collect();
        let mut search_index = SearchIndex::open(data_dir.join("index.db")).ok();
        let session_drafts = if let Some(idx) = search_index.as_mut() {
            let _ = idx.reindex_workspaces(&workspaces);
            idx.load_drafts()
        } else {
            HashMap::new()
        };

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

        let initial_draft = session_drafts
            .get(&active_session_id)
            .cloned()
            .unwrap_or_default();
        let initial_cursor = initial_draft.len();

        let app = Self {
            store,
            search_index,
            workspaces,
            active_workspace_id,
            active_session_id,
            active_section: ActiveSection::Session,
            active_tab: SessionTab::Chat,
            sidebar_visible: true,
            overlay: ActiveOverlay::None,
            input_focus: InputFocus::Composer,
            search_query: String::new(),
            show_all_sessions: HashSet::new(),
            models: default_models(),
            providers,
            composer_text: initial_draft,
            cursor_pos: initial_cursor,
            session_drafts,
            ws_group_by: WorkspaceGroupBy::Workspace,
            ws_order_by: WorkspaceOrderBy::LastUpdated,
            ws_archive_filter: ArchiveFilter::HideArchived,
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
            rename_buffer: String::new(),
            provider_key_buffer: String::new(),
            is_generating: false,
            right_panel_open: false,
            right_panel_fullscreen: false,
            right_panel_mode: RightPanelMode::Start,
            right_panel_files: vec![],
            right_panel_subdir: std::path::PathBuf::new(),
            right_panel_preview: None,
            right_panel_terminal_log: String::new(),
            terminal_input: String::new(),
            attached_files: vec![],
            plan_mode: false,
            session_goal: None,
            status_toast: None,
            trajectory_query: String::new(),
            traj_sort_duration: false,
            traj_show_turns: true,
            traj_show_calls: true,
            traj_show_subcalls: true,
            settings,
            automation_tab: AutomationTab::Enabled,
            automation_tasks,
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
        self.workspaces
            .iter()
            .find(|w| w.id == self.active_workspace_id)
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

    fn switch_draft(&mut self, new_session_id: Uuid) {
        let old_id = self.active_session_id;
        if old_id == new_session_id {
            return;
        }
        if let Some(idx) = &self.search_index {
            let _ = idx.save_draft(old_id, &self.composer_text);
        }
        if self.composer_text.is_empty() {
            self.session_drafts.remove(&old_id);
        } else {
            self.session_drafts
                .insert(old_id, std::mem::take(&mut self.composer_text));
        }
        self.composer_text = self
            .session_drafts
            .get(&new_session_id)
            .cloned()
            .unwrap_or_default();
        self.cursor_pos = self.composer_text.len();
    }

    fn expand_workspace_root(&self) -> std::path::PathBuf {
        let raw = self
            .active_workspace()
            .map(|w| w.root_path.clone())
            .unwrap_or_else(|| ".".into());
        if let Some(rest) = raw.strip_prefix("~/")
            && let Ok(home) = std::env::var("HOME")
        {
            return std::path::PathBuf::from(home).join(rest);
        }
        std::path::PathBuf::from(raw)
    }

    pub fn open_workspace_files(&mut self) {
        self.right_panel_subdir.clear();
        self.refresh_workspace_files();
    }

    pub fn preview_workspace_file(&mut self, filename: &str) {
        let path = self
            .resolve_workspace_path()
            .join(&self.right_panel_subdir)
            .join(filename);
        let content = std::fs::read_to_string(&path)
            .map(|s| s.chars().take(3000).collect())
            .unwrap_or_else(|e| format!("Unable to read file: {}", e));
        self.right_panel_preview = Some((filename.to_string(), content));
    }

    pub fn run_workspace_command(&mut self, cmd: &str) {
        let root = self.expand_workspace_root();
        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(&root)
            .output();
        match out {
            Ok(o) => {
                let stdout = String::from_utf8_lossy(&o.stdout);
                let stderr = String::from_utf8_lossy(&o.stderr);
                self.right_panel_terminal_log =
                    format!("$ {}\n{}{}", cmd, stdout, stderr).trim().to_string();
            }
            Err(e) => {
                self.right_panel_terminal_log = format!("$ {}\nError: {}", cmd, e);
            }
        }
    }

    pub fn persist_workspaces(&mut self) {
        let _ = self.store.save(&self.workspaces);
        if let Some(idx) = self.search_index.as_mut() {
            let _ = idx.reindex_workspaces(&self.workspaces);
        }
    }

    pub fn select_session(&mut self, ws_id: Uuid, sess_id: Uuid) {
        self.switch_draft(sess_id);
        self.active_workspace_id = ws_id;
        self.active_session_id = sess_id;
        self.active_section = ActiveSection::Session;
        self.overlay.close();

        if let Some(client) = self.dsh_client.clone()
            && let Some(ws) = self.workspaces.iter().find(|w| w.id == ws_id) {
                let path = ws.root_path.clone();
                let sid = sess_id.to_string();
                self.runtime.spawn(async move {
                    let _ = client.set_working_directory(&sid, &path).await;
                });
            }
    }

    pub fn create_new_session(&mut self) {
        let ws_id = self.active_workspace_id;
        self.create_session_in_workspace(ws_id);
    }

    pub fn create_session_in_workspace(&mut self, ws_id: Uuid) {
        let new_id = Uuid::new_v4();
        self.switch_draft(new_id);
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            let new_sess = Session {
                id: new_id,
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
            self.active_session_id = new_id;
            self.active_section = ActiveSection::Session;
            ws.expanded = true;
            ws.sessions.insert(0, new_sess);
            let _ = self.store.save(&self.workspaces);
        }
    }

    pub fn add_workspace(&mut self, name: String, root_path: String) {
        let ws_id = Uuid::new_v4();
        let sess_id = Uuid::new_v4();
        self.switch_draft(sess_id);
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
                model_id: "gemini-4-hydrogen".into(),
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

    pub fn start_edit_provider(&mut self, provider_id: String) {
        let existing = self
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .and_then(|p| p.api_key.clone())
            .unwrap_or_default();
        self.input_focus = InputFocus::EditProviderKey(provider_id);
        self.provider_key_buffer = existing;
    }

    pub fn save_editing_provider(&mut self) {
        let InputFocus::EditProviderKey(pid) =
            std::mem::replace(&mut self.input_focus, InputFocus::Composer)
        else {
            return;
        };
        let key = self.provider_key_buffer.trim().to_string();
        self.provider_key_buffer.clear();
        if let Some(p) = self.providers.iter_mut().find(|p| p.id == pid) {
            p.api_key = if key.is_empty() { None } else { Some(key) };
        }
        let _ = self.store.save_providers(&self.providers);
    }

    pub fn toggle_pin_session(&mut self, ws_id: Uuid, sess_id: Uuid) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id)
            && let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == sess_id) {
                sess.pinned = !sess.pinned;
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
                self.session_drafts.remove(&sess_id);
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
                self.select_session(next_ws, next_sess);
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
        self.overlay.close();
        if self.active_workspace_id == ws_id
            && let Some(first_ws) = self.workspaces.first() {
                let fws = first_ws.id;
                if let Some(first_sess) = first_ws.sessions.first() {
                    self.select_session(fws, first_sess.id);
                } else {
                    self.active_workspace_id = fws;
                    self.create_new_session();
                }
            }
        let _ = self.store.save(&self.workspaces);
    }

    pub fn start_rename_session(&mut self, sess_id: Uuid, current_title: String) {
        self.input_focus = InputFocus::RenameSession(sess_id);
        self.rename_buffer = current_title;
    }

    pub fn commit_rename_session(&mut self) {
        let InputFocus::RenameSession(sess_id) =
            std::mem::replace(&mut self.input_focus, InputFocus::Composer)
        else {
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

    pub fn open_settings(&mut self, tab: SettingsTab) {
        self.overlay = ActiveOverlay::Settings(tab);
        self.input_focus = InputFocus::Composer;
    }

    pub fn close_settings(&mut self) {
        if self.overlay.is_settings() {
            self.overlay.close();
        }
        if matches!(self.input_focus, InputFocus::EditProviderKey(_)) {
            self.input_focus = InputFocus::Composer;
            self.provider_key_buffer.clear();
        }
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
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id)
            && let Some(orig) = ws.sessions.iter().find(|s| s.id == cur_sess_id).cloned() {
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
        cx.notify();
    }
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
        let settings_tab = self.overlay.settings_tab();

        div()
            .id("harness-root")
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.overlay.is_open() && !this.overlay.is_settings() {
                        this.overlay.close();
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
            .when(!self.right_panel_fullscreen, |root| {
                root.when_some(session, |r, sess| {
                    r.child(render_main_pane(self, &sess, &theme, cx))
                })
            })
            .when(self.right_panel_open, |root| {
                root.child(render_right_panel(self, &theme, cx))
            })
            .when_some(settings_tab, |root, tab| {
                root.child(
                    deferred(render_settings_modal(self, tab, &theme, cx)).with_priority(100),
                )
            })
            .when_some(self.status_toast.clone(), |root, msg| {
                root.child(
                    deferred(
                        div()
                            .absolute()
                            .top(px(12.0))
                            .right(px(20.0))
                            .px_3p5()
                            .py_2()
                            .rounded_xl()
                            .bg(theme.badge_bg)
                            .shadow_lg()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_xs()
                            .text_color(gpui::white())
                            .child(msg)
                            .child(
                                div()
                                    .id("dismiss-toast-btn")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.status_toast = None;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    )
                    .with_priority(120),
                )
            })
    }
}
