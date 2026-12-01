use crate::overlay::{ActiveOverlay, InputFocus};
use crate::settings_modal::SettingsTab;
use crate::state::{HarnessApp, PendingApproval};
use chrono::Utc;
use gpui::{Context, KeyDownEvent, Window};
use open_harness_core::{
    AgentEvent, ApprovalDecision, ChatCompletionMessage, ExecutionMode, Message, MessageRole,
    Session, TelemetryStats, TrajectoryStep, parse_markdown_blocks, spawn_agent_loop,
};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use uuid::Uuid;

impl HarnessApp {
    pub fn resolve_approval(&mut self, decision: ApprovalDecision, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_approval.take() else {
            return;
        };
        let rt = self.runtime.clone();
        rt.spawn(async move {
            if let Some(tx) = pending.responder.lock().await.take() {
                let _ = tx.send(decision);
            }
        });
        cx.notify();
    }

    pub fn submit_composer(&mut self, cx: &mut Context<Self>) {
        let raw_prompt = self.composer_text.trim().to_string();
        if raw_prompt.is_empty() && self.attached_files.is_empty() {
            self.status_toast = Some("Type a message or attach a file first.".into());
            cx.notify();
            return;
        }
        self.composer_text.clear();
        self.cursor_pos = 0;
        self.session_drafts.remove(&self.active_session_id);
        if let Some(idx) = &self.search_index {
            let _ = idx.save_draft(self.active_session_id, "");
        }
        self.overlay.close();
        self.status_toast = None;

        // Built-in slash commands
        if raw_prompt == "/clear" {
            if let Some(sess) = self.active_session_mut() {
                sess.messages.clear();
                sess.trajectory.clear();
                sess.telemetry = TelemetryStats::default();
            }
            self.persist_workspaces();
            cx.notify();
            return;
        }
        if raw_prompt == "/compact" {
            self.compact_active_session();
            cx.notify();
            return;
        }
        if raw_prompt == "/export" {
            self.export_active_session();
            cx.notify();
            return;
        }
        if raw_prompt == "/plan" {
            self.plan_mode = !self.plan_mode;
            self.status_toast = Some(if self.plan_mode {
                "Entered Plan mode".into()
            } else {
                "Exited Plan mode".into()
            });
            cx.notify();
            return;
        }
        if let Some(goal_rest) = raw_prompt.strip_prefix("/goal") {
            let g = goal_rest.trim().to_string();
            if g.is_empty() {
                self.session_goal = None;
                self.status_toast = Some("Cleared session goal.".into());
            } else {
                self.session_goal = Some(g);
                self.status_toast = Some("Updated session goal.".into());
            }
            cx.notify();
            return;
        }

        // Build final prompt including attached files & active plan/goal context
        let mut prompt = String::new();
        if self.plan_mode {
            prompt.push_str("[Plan Mode: outline your step-by-step plan before executing]\n\n");
        }
        if let Some(goal) = &self.session_goal {
            prompt.push_str(&format!("[Session Goal: {}]\n\n", goal));
        }
        for af in std::mem::take(&mut self.attached_files) {
            prompt.push_str(&format!(
                "Attached file `{}` ({}):\n```\n{}\n```\n\n",
                af.name, af.path, af.preview
            ));
        }
        prompt.push_str(&raw_prompt);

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

        let started = std::time::Instant::now();
        let ctx_window = model_cfg.context_window;
        let ws_root = self.resolve_workspace_path();
        let active_mode = self
            .active_session()
            .map(|s| s.mode)
            .unwrap_or(self.settings.default_permission);
        let assistant_msg_id = Uuid::new_v4();
        if let Some(sess) = self.active_session_mut() {
            sess.messages.push(Message {
                id: assistant_msg_id,
                role: MessageRole::Assistant,
                blocks: vec![],
                raw_markdown: String::new(),
                usage_tokens: None,
                elapsed_label: None,
                created_at: Utc::now(),
            });
        }
        self.is_generating = true;
        self.runtime_status = "Rust Agent (running)".into();
        cx.notify();

        let exec_mode = if self.agent_teamwork_enabled {
            ExecutionMode::AgentTeamwork
        } else if self.plan_mode {
            ExecutionMode::Plan
        } else {
            ExecutionMode::Standard
        };

        let mut rx = {
            let _guard = rt.enter();
            let cancel = Arc::new(AtomicBool::new(false));
            self.cancel_generation = Some(cancel.clone());
            spawn_agent_loop(
                provider_cfg,
                model_cfg,
                history,
                ws_root,
                active_mode,
                exec_mode,
                cancel,
            )
        };

        cx.spawn(async move |this, cx| {
            while let Some(ev) = rx.recv().await {
                let is_terminal = matches!(
                    ev,
                    AgentEvent::FinalAnswer(_) | AgentEvent::Error(_) | AgentEvent::Stopped
                );
                let elapsed_ms = started.elapsed().as_millis().max(1) as u64;

                let _ = this.update(cx, |app, cx| {
                    if let AgentEvent::ApprovalRequired {
                        tool_name,
                        reason,
                        responder,
                    } = ev
                    {
                        app.pending_approval = Some(PendingApproval {
                            tool_name,
                            reason,
                            responder,
                        });
                        cx.notify();
                        return;
                    }

                    if let Some(ws) = app.workspaces.iter_mut().find(|w| w.id == target_ws)
                        && let Some(sess) = ws.sessions.iter_mut().find(|s| s.id == target_sess)
                    {
                        match ev {
                            AgentEvent::ApprovalRequired { .. } => {}
                            AgentEvent::ToolExecuted {
                                tool_name,
                                args_json,
                                result,
                                duration_ms,
                            } => {
                                let idx = sess.trajectory.len() + 1;
                                let turn = sess.telemetry.turns.max(1);
                                let preview: String = result.chars().take(120).collect();
                                sess.trajectory.push(TrajectoryStep {
                                    step_index: idx,
                                    kind: "TOOL".into(),
                                    turn,
                                    tool_name: tool_name.clone(),
                                    summary: format!("{} → {}", args_json, preview),
                                    payload_json: args_json,
                                    result_preview: result,
                                    schema_desc: format!("Built-in Rust tool `{}`", tool_name),
                                    started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                                    status: "Completed".into(),
                                    duration_ms,
                                    tokens: 0,
                                });
                                sess.telemetry.steps += 1;
                            }
                            AgentEvent::FinalAnswer(res) => {
                                app.is_generating = false;
                                app.runtime_status = "Rust Agent".into();
                                if let Some(msg) =
                                    sess.messages.iter_mut().find(|m| m.id == assistant_msg_id)
                                {
                                    msg.raw_markdown = res.content.clone();
                                    msg.blocks = parse_markdown_blocks(&res.content);
                                    msg.usage_tokens = Some(res.total_tokens);
                                    msg.elapsed_label = Some(format!(
                                        "{:02}:{:02}",
                                        (elapsed_ms / 1000) / 60,
                                        (elapsed_ms / 1000) % 60
                                    ));
                                }
                                let idx = sess.trajectory.len() + 1;
                                let turn = sess.telemetry.turns.max(1);
                                sess.trajectory.push(TrajectoryStep {
                                    step_index: idx,
                                    kind: "ASSISTANT".into(),
                                    turn,
                                    tool_name: "assistant".into(),
                                    summary: res.content.chars().take(120).collect(),
                                    payload_json: serde_json::json!({
                                        "prompt_tokens": res.prompt_tokens,
                                        "completion_tokens": res.completion_tokens,
                                        "cached_tokens": res.cached_tokens,
                                    })
                                    .to_string(),
                                    result_preview: res.content,
                                    schema_desc: "Native Agent Loop response".into(),
                                    started_at: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                                    status: "Completed".into(),
                                    duration_ms: elapsed_ms,
                                    tokens: res.total_tokens,
                                });
                                update_telemetry_exact(
                                    sess,
                                    res.prompt_tokens,
                                    res.completion_tokens,
                                    res.total_tokens,
                                    res.cached_tokens,
                                    elapsed_ms,
                                    ctx_window,
                                );
                            }
                            AgentEvent::Error(err) => {
                                app.is_generating = false;
                                app.runtime_status = "Rust Agent".into();
                                if let Some(msg) =
                                    sess.messages.iter_mut().find(|m| m.id == assistant_msg_id)
                                {
                                    let text = format!("Error: {}", err);
                                    msg.raw_markdown = text.clone();
                                    msg.blocks = parse_markdown_blocks(&text);
                                }
                            }
                            AgentEvent::Delta(delta) => {
                                // Live streaming: append the token to the in-flight assistant message.
                                if let Some(msg) =
                                    sess.messages.iter_mut().find(|m| m.id == assistant_msg_id)
                                {
                                    msg.raw_markdown.push_str(&delta);
                                    msg.blocks = parse_markdown_blocks(&msg.raw_markdown);
                                }
                            }
                            AgentEvent::Stopped => {
                                app.is_generating = false;
                                app.runtime_status = "Rust Agent".into();
                                app.cancel_generation = None;
                                let note = "\n\n*— Generation stopped by user —*".to_string();
                                if let Some(msg) =
                                    sess.messages.iter_mut().find(|m| m.id == assistant_msg_id)
                                    && !msg.raw_markdown.is_empty()
                                {
                                    msg.raw_markdown.push_str(&note);
                                    msg.blocks = parse_markdown_blocks(&msg.raw_markdown);
                                }
                            }
                        }
                    }
                    if is_terminal {
                        app.persist_workspaces();
                    }
                    cx.notify();
                });

                if is_terminal {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        // Cmd+P opens Workspace files in right panel
        if key == "p" && (mods.platform || mods.control) {
            self.open_workspace_files();
            cx.notify();
            return;
        }

        // Cmd+, toggles Settings modal
        if key == "," && (mods.platform || mods.control) {
            if self.overlay.is_settings() {
                self.close_settings();
            } else {
                self.open_settings(SettingsTab::General);
            }
            cx.notify();
            return;
        }

        // Escape always dismisses the topmost active input or overlay layer
        if key == "escape" {
            match self.input_focus {
                InputFocus::EditProviderKey(_) => {
                    self.input_focus = InputFocus::Composer;
                    self.provider_key_buffer.clear();
                }
                InputFocus::RenameSession(_) => {
                    self.input_focus = InputFocus::Composer;
                    self.rename_buffer.clear();
                }
                InputFocus::Search => {
                    self.input_focus = InputFocus::Composer;
                    self.search_query.clear();
                }
                InputFocus::TrajectorySearch => {
                    self.input_focus = InputFocus::Composer;
                    self.trajectory_query.clear();
                }
                InputFocus::TerminalInput => {
                    self.input_focus = InputFocus::Composer;
                }
                InputFocus::Composer => {
                    self.overlay.close();
                }
            }
            cx.notify();
            return;
        }

        // When Settings modal is open without an active key editor, ignore background typing
        if self.overlay.is_settings() && !matches!(self.input_focus, InputFocus::EditProviderKey(_))
        {
            return;
        }

        // Cmd+V / Ctrl+V Paste routed strictly by InputFocus
        if key == "v" && (mods.platform || mods.control) {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                match self.input_focus {
                    InputFocus::EditProviderKey(_) => self.provider_key_buffer.push_str(text.trim()),
                    InputFocus::RenameSession(_) => self.rename_buffer.push_str(&text),
                    InputFocus::Search => self.search_query.push_str(&text),
                    InputFocus::TrajectorySearch => self.trajectory_query.push_str(&text),
                    InputFocus::TerminalInput => self.terminal_input.push_str(text.trim()),
                    InputFocus::Composer => self.insert_composer_str(&text),
                }
                cx.notify();
            }
            return;
        }

        // Cmd+Backspace clears active buffer
        if key == "backspace" && (mods.platform || mods.control) {
            match self.input_focus {
                InputFocus::EditProviderKey(_) => self.provider_key_buffer.clear(),
                InputFocus::RenameSession(_) => self.rename_buffer.clear(),
                InputFocus::Search => self.search_query.clear(),
                InputFocus::TrajectorySearch => self.trajectory_query.clear(),
                InputFocus::TerminalInput => self.terminal_input.clear(),
                InputFocus::Composer => {
                    self.composer_text.clear();
                    self.cursor_pos = 0;
                    self.cursor_visible = true;
                }
            }
            cx.notify();
            return;
        }

        // Composer-only cursor navigation
        if self.input_focus == InputFocus::Composer {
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
            match self.input_focus {
                InputFocus::EditProviderKey(_) => {
                    self.save_editing_provider();
                    cx.notify();
                }
                InputFocus::RenameSession(_) => {
                    self.commit_rename_session();
                    cx.notify();
                }
                InputFocus::Search | InputFocus::TrajectorySearch => {}
                InputFocus::TerminalInput => {
                    let cmd = self.terminal_input.trim().to_string();
                    self.terminal_input.clear();
                    if !cmd.is_empty() {
                        self.run_workspace_command(&cmd);
                    }
                    cx.notify();
                }
                InputFocus::Composer => {
                    if mods.shift {
                        self.insert_composer_str("\n");
                        cx.notify();
                    } else {
                        self.submit_composer(cx);
                    }
                }
            }
            return;
        }

        if key == "backspace" {
            match self.input_focus {
                InputFocus::EditProviderKey(_) => {
                    self.provider_key_buffer.pop();
                }
                InputFocus::RenameSession(_) => {
                    self.rename_buffer.pop();
                }
                InputFocus::Search => {
                    self.search_query.pop();
                }
                InputFocus::TrajectorySearch => {
                    self.trajectory_query.pop();
                }
                InputFocus::TerminalInput => {
                    self.terminal_input.pop();
                }
                InputFocus::Composer => {
                    let pos = self.cursor_pos.min(self.composer_text.len());
                    if pos > 0 {
                        let prev = self.prev_char_boundary(pos);
                        self.composer_text.drain(prev..pos);
                        self.cursor_pos = prev;
                        self.cursor_visible = true;
                    }
                }
            }
            cx.notify();
            return;
        }

        if let Some(ch) = &event.keystroke.key_char
            && !mods.platform
            && !mods.control
        {
            match self.input_focus {
                InputFocus::EditProviderKey(_) => self.provider_key_buffer.push_str(ch),
                InputFocus::RenameSession(_) => self.rename_buffer.push_str(ch),
                InputFocus::Search => self.search_query.push_str(ch),
                InputFocus::TrajectorySearch => self.trajectory_query.push_str(ch),
                InputFocus::TerminalInput => self.terminal_input.push_str(ch),
                InputFocus::Composer => {
                    if self.overlay != ActiveOverlay::None && !self.overlay.is_settings() {
                        self.overlay.close();
                    }
                    self.insert_composer_str(ch);
                }
            }
            cx.notify();
        }
    }
}

pub fn update_telemetry_exact(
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
