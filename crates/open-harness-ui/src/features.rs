use crate::right_panel::RightPanelMode;
use crate::state::{AttachedFile, AutomationTab, AutomationTask, HarnessApp};
use chrono::Utc;
use gpui::{Context, PathPromptOptions};
use open_harness_core::{Message, MessageRole, parse_markdown_blocks};
use std::path::PathBuf;
use uuid::Uuid;

impl HarnessApp {
    pub fn pick_files_to_attach(&mut self, cx: &mut Context<Self>) {
        self.overlay.close();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Select files to attach".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    for p in paths {
                        app.attach_path(p);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn attach_path(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        let preview = std::fs::read_to_string(&path)
            .map(|s| s.chars().take(4000).collect())
            .unwrap_or_else(|_| format!("[binary or unreadable file: {}]", path.display()));
        let path_str = path.to_string_lossy().to_string();
        if !self.attached_files.iter().any(|f| f.path == path_str) {
            self.attached_files.push(AttachedFile {
                name,
                path: path_str,
                preview,
            });
        }
    }

    pub fn remove_attached_file(&mut self, idx: usize) {
        if idx < self.attached_files.len() {
            self.attached_files.remove(idx);
        }
    }

    pub fn pick_workspace_folder(&mut self, cx: &mut Context<Self>) {
        self.overlay.close();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open Workspace Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                let name = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "workspace".into());
                let path_str = dir.to_string_lossy().to_string();
                let _ = this.update(cx, |app, cx| {
                    app.add_workspace(name, path_str);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn compact_active_session(&mut self) {
        self.overlay.close();
        if let Some(sess) = self.active_session_mut() {
            if sess.messages.len() <= 2 {
                self.status_toast = Some("Session is already compact.".into());
                return;
            }
            let count = sess.messages.len();
            let last = sess.messages.pop();
            let summary = format!(
                "### Compacted History\nCompacted **{}** earlier messages into a concise checkpoint to free context window.",
                count - 1
            );
            sess.messages.clear();
            sess.messages.push(Message {
                id: Uuid::new_v4(),
                role: MessageRole::System,
                blocks: parse_markdown_blocks(&summary),
                raw_markdown: summary,
                usage_tokens: Some(120),
                elapsed_label: None,
                created_at: Utc::now(),
            });
            if let Some(m) = last {
                sess.messages.push(m);
            }
            sess.telemetry.context_used_percent =
                (sess.telemetry.context_used_percent / 3).max(1);
            self.status_toast = Some(format!("Compacted {} messages.", count - 1));
        }
        self.persist_workspaces();
    }

    pub fn export_active_session(&mut self) {
        self.overlay.close();
        let Some(sess) = self.active_session().cloned() else {
            return;
        };
        let downloads = std::env::var("HOME")
            .map(|h| PathBuf::from(h).join("Downloads"))
            .unwrap_or_else(|_| PathBuf::from("."));
        let safe_title: String = sess
            .title
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .take(32)
            .collect();
        let filename = format!("open-harness-{}.md", safe_title.trim_matches('-'));
        let out_path = downloads.join(filename);

        let mut md = format!("# {}\n\nExported at {}\n\n", sess.title, Utc::now());
        for m in &sess.messages {
            let role = match m.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
                MessageRole::System => "System",
            };
            md.push_str(&format!("## {}\n\n{}\n\n", role, m.raw_markdown));
        }
        if !sess.trajectory.is_empty() {
            md.push_str("## Trajectory\n\n");
            for step in &sess.trajectory {
                md.push_str(&format!(
                    "- **#{} [{}] {}** ({} ms): {}\n",
                    step.step_index, step.kind, step.tool_name, step.duration_ms, step.summary
                ));
            }
        }
        if std::fs::write(&out_path, md).is_ok() {
            let _ = std::process::Command::new("open")
                .args(["-R", &out_path.to_string_lossy()])
                .spawn();
            self.status_toast = Some(format!("Exported to {}", out_path.display()));
        }
    }

    pub fn navigate_workspace_dir(&mut self, entry: &str) {
        if entry == ".." {
            self.right_panel_subdir.pop();
        } else {
            self.right_panel_subdir.push(entry);
        }
        self.refresh_workspace_files();
    }

    pub fn refresh_workspace_files(&mut self) {
        self.right_panel_open = true;
        self.right_panel_mode = RightPanelMode::Files;
        self.right_panel_preview = None;
        let base = self.resolve_workspace_path();
        let target = base.join(&self.right_panel_subdir);
        let mut entries = Vec::new();
        if !self.right_panel_subdir.as_os_str().is_empty() {
            entries.push(("..".to_string(), true));
        }
        if let Ok(rd) = std::fs::read_dir(&target) {
            let mut children = Vec::new();
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
                children.push((name, is_dir));
            }
            children.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            entries.extend(children);
        }
        self.right_panel_files = entries;
    }

    pub fn resolve_workspace_path(&self) -> PathBuf {
        let raw = self
            .active_workspace()
            .map(|w| w.root_path.clone())
            .unwrap_or_else(|| ".".into());
        if let Some(rest) = raw.strip_prefix("~/")
            && let Ok(home) = std::env::var("HOME")
        {
            return PathBuf::from(home).join(rest);
        }
        PathBuf::from(raw)
    }

    pub fn create_automation_task(&mut self) {
        let idx = self.automation_tasks.len() + 1;
        let ws_name = self
            .active_workspace()
            .map(|w| w.name.clone())
            .unwrap_or_else(|| "workspace".into());
        self.automation_tasks.insert(
            0,
            AutomationTask {
                id: Uuid::new_v4(),
                title: format!("Check {} health #{}", ws_name, idx),
                schedule: "Every day · 09:00".into(),
                prompt: format!("Review git status and recent changes in {}", ws_name),
                status: AutomationTab::Enabled,
            },
        );
    }

    pub fn toggle_automation_task(&mut self, id: Uuid) {
        if let Some(task) = self.automation_tasks.iter_mut().find(|t| t.id == id) {
            task.status = match task.status {
                AutomationTab::Enabled => AutomationTab::Paused,
                _ => AutomationTab::Enabled,
            };
        }
    }

    pub fn delete_automation_task(&mut self, id: Uuid) {
        self.automation_tasks.retain(|t| t.id != id);
    }
}
