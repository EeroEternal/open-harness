use crate::icons::dsh_icon;
use crate::overlay::InputFocus;
use crate::state::HarnessApp;
use crate::theme::HarnessTheme;
use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightPanelMode {
    #[default]
    Start,
    Files,
    Terminal,
    Browser,
    MoreTools,
}

impl RightPanelMode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Files => "Workspace files",
            Self::Terminal => "Terminal",
            Self::Browser => "Browser",
            Self::MoreTools => "More tools",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Start => "globe-outline",
            Self::Files => "folder-open-outline",
            Self::Terminal => "code-outline",
            Self::Browser => "globe-outline",
            Self::MoreTools => "apps-add-outline",
        }
    }
}

pub fn render_right_panel(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let mode = app.right_panel_mode;

    div()
        .when(app.right_panel_fullscreen, |d| d.flex_1())
        .when(!app.right_panel_fullscreen, |d| d.w(px(460.0)).flex_shrink_0())
        .min_w_0()
        .h_full()
        .bg(theme.main_bg)
        .border_l_1()
        .border_color(theme.border_subtle)
        .flex()
        .flex_col()
        // Top Header Bar (matches DeepSeek Harness right panel 1:1)
        .child(
            div()
                .h(px(44.0))
                .px_4()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(mode != RightPanelMode::Start, |row| {
                            row.child(
                                div()
                                    .id("rp-back-start")
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.hover_bg))
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.right_panel_mode = RightPanelMode::Start;
                                        cx.notify();
                                    }))
                                    .child("←"),
                            )
                        })
                        .child(dsh_icon(mode.icon(), 15.0, theme.text_secondary))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(mode.title()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("rp-split-btn")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.right_panel_mode = RightPanelMode::Start;
                                    cx.notify();
                                }))
                                .child(dsh_icon(
                                    "compare-split-outline",
                                    15.0,
                                    theme.text_secondary,
                                )),
                        )
                        .child(
                            div()
                                .id("rp-fullscreen-btn")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.right_panel_fullscreen = !this.right_panel_fullscreen;
                                    cx.notify();
                                }))
                                .child(dsh_icon(
                                    "fullscreen-outline",
                                    15.0,
                                    theme.text_secondary,
                                )),
                        )
                        .child(
                            div()
                                .id("rp-close-btn")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.right_panel_open = false;
                                    this.right_panel_fullscreen = false;
                                    cx.notify();
                                }))
                                .child(dsh_icon(
                                    "panel-left-outline",
                                    15.0,
                                    theme.text_secondary,
                                )),
                        ),
                ),
        )
        // Panel Body
        .child(match mode {
            RightPanelMode::Start => render_start_view(theme, cx).into_any_element(),
            RightPanelMode::Files => render_files_view(app, theme, cx).into_any_element(),
            RightPanelMode::Terminal => render_terminal_view(app, theme, cx).into_any_element(),
            RightPanelMode::Browser => render_browser_view(theme).into_any_element(),
            RightPanelMode::MoreTools => render_more_tools_view(app, theme).into_any_element(),
        })
}

fn render_start_view(theme: &HarnessTheme, cx: &mut Context<HarnessApp>) -> impl IntoElement {
    div()
        .flex_1()
        .px_6()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        // Centered Compass Emblem
        .child(
            div()
                .mb_3()
                .size(px(46.0))
                .rounded_full()
                .bg(theme.sidebar_bg)
                .flex()
                .items_center()
                .justify_center()
                .child(dsh_icon("globe-outline", 24.0, theme.text_muted)),
        )
        // 4 Action Cards (1:1 with DeepSeek Harness Start screen)
        .child(start_card(
            "rp-card-files",
            "folder-open-outline",
            theme.tool_fg,
            "Workspace files",
            "Browse files in this session's workspace",
            "⌘ P",
            theme,
            cx.listener(|this, _, _, cx| {
                this.open_workspace_files();
                cx.notify();
            }),
        ))
        .child(start_card(
            "rp-card-terminal",
            "code-outline",
            theme.accent_blue,
            "New terminal",
            "Run commands in the Session workspace",
            "⌃ `",
            theme,
            cx.listener(|this, _, _, cx| {
                this.right_panel_mode = RightPanelMode::Terminal;
                cx.notify();
            }),
        ))
        .child(start_card(
            "rp-card-browser",
            "globe-outline",
            theme.accent_blue,
            "Browser",
            "Browse web pages",
            "⌘ T",
            theme,
            cx.listener(|this, _, _, cx| {
                this.right_panel_mode = RightPanelMode::Browser;
                cx.notify();
            }),
        ))
        .child(start_card(
            "rp-card-more",
            "apps-add-outline",
            theme.text_muted,
            "More tools",
            "",
            "",
            theme,
            cx.listener(|this, _, _, cx| {
                this.right_panel_mode = RightPanelMode::MoreTools;
                cx.notify();
            }),
        ))
}

#[allow(clippy::too_many_arguments)]
fn start_card(
    id: &'static str,
    icon_name: &'static str,
    icon_color: gpui::Rgba,
    title: &'static str,
    subtitle: &'static str,
    shortcut: &'static str,
    theme: &HarnessTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .max_w(px(360.0))
        .px_4()
        .py_3p5()
        .rounded_xl()
        .bg(theme.card_bg)
        .border_1()
        .border_color(theme.border_subtle)
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover_bg))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .on_click(on_click)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(dsh_icon(icon_name, 18.0, icon_color))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(title),
                        )
                        .when(!subtitle.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(subtitle),
                            )
                        }),
                ),
        )
        .when(!shortcut.is_empty(), |row| {
            row.child(div().text_xs().text_color(theme.text_muted).child(shortcut))
        })
}

fn render_files_view(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let root = app
        .active_workspace()
        .map(|w| w.root_path.clone())
        .unwrap_or_else(|| ".".into());

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .px_4()
                .py_2()
                .border_b_1()
                .border_color(theme.border_subtle)
                .text_xs()
                .text_color(theme.text_muted)
                .child(root),
        )
        .child(
            div()
                .id("rp-files-scroll")
                .flex_1()
                .overflow_y_scroll()
                .p_3()
                .flex()
                .flex_col()
                .gap_1()
                .when_some(app.right_panel_preview.clone(), |col, (fname, content)| {
                    col.child(
                        div()
                            .mb_2()
                            .p_3()
                            .rounded_lg()
                            .bg(theme.code_bg)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(theme.text_primary)
                                            .child(fname),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("rp-attach-preview")
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(theme.accent_blue)
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(gpui::white())
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if let Some((ref name, _)) =
                                                                this.right_panel_preview
                                                            {
                                                                let p = this
                                                                    .resolve_workspace_path()
                                                                    .join(&this.right_panel_subdir)
                                                                    .join(name);
                                                                this.attach_path(p);
                                                                cx.notify();
                                                            }
                                                        },
                                                    ))
                                                    .child("Attach"),
                                            )
                                            .child(
                                                div()
                                                    .id("rp-close-preview")
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.right_panel_preview = None;
                                                        cx.notify();
                                                    }))
                                                    .child("Close"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_secondary)
                                    .child(content),
                            ),
                    )
                })
                .children(app.right_panel_files.iter().enumerate().map(|(i, (name, is_dir))| {
                    let fname = name.clone();
                    let dir_flag = *is_dir;
                    div()
                        .id(gpui::SharedString::from(format!("rp-file-{}", i)))
                        .px_2p5()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover_bg))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(theme.text_primary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if dir_flag {
                                this.navigate_workspace_dir(&fname);
                            } else {
                                this.preview_workspace_file(&fname);
                            }
                            cx.notify();
                        }))
                        .child(dsh_icon(
                            if dir_flag {
                                "folder-close"
                            } else {
                                "code-outline"
                            },
                            14.0,
                            theme.text_secondary,
                        ))
                        .child(name.clone())
                })),
        )
}

fn render_terminal_view(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let focused = app.input_focus == InputFocus::TerminalInput;
    div()
        .flex_1()
        .min_h_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(quick_cmd_btn("term-git", "git status", theme, cx))
                .child(quick_cmd_btn("term-ls", "ls -la", theme, cx)),
        )
        .child(
            div()
                .id("rp-term-scroll")
                .flex_1()
                .overflow_y_scroll()
                .p_3()
                .rounded_lg()
                .bg(theme.code_bg)
                .border_1()
                .border_color(theme.border_subtle)
                .text_xs()
                .text_color(theme.text_primary)
                .child(if app.right_panel_terminal_log.is_empty() {
                    "Type a shell command below and press Enter (runs in active workspace)."
                        .to_string()
                } else {
                    app.right_panel_terminal_log.clone()
                }),
        )
        // Interactive shell command input
        .child(
            div()
                .id("rp-term-input")
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(theme.card_bg)
                .border_1()
                .border_color(if focused {
                    theme.accent_blue
                } else {
                    theme.border_strong
                })
                .cursor_text()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .on_click(cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus_handle);
                    this.input_focus = InputFocus::TerminalInput;
                    cx.notify();
                }))
                .child(div().text_color(theme.accent_blue).child("$"))
                .child(
                    div()
                        .flex_1()
                        .text_color(if app.terminal_input.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .child(if app.terminal_input.is_empty() {
                            if focused {
                                "|".to_string()
                            } else {
                                "Run command in workspace...".to_string()
                            }
                        } else if focused {
                            format!("{}|", app.terminal_input)
                        } else {
                            app.terminal_input.clone()
                        }),
                ),
        )
}

fn quick_cmd_btn(
    id: &'static str,
    cmd: &'static str,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_md()
        .bg(theme.sidebar_bg)
        .border_1()
        .border_color(theme.border_subtle)
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover_bg))
        .text_xs()
        .text_color(theme.text_primary)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.run_workspace_command(cmd);
            cx.notify();
        }))
        .child(format!("$ {}", cmd))
}

fn render_browser_view(theme: &HarnessTheme) -> impl IntoElement {
    div()
        .flex_1()
        .p_6()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(dsh_icon("globe-outline", 32.0, theme.text_muted))
        .child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child("Embedded browser sidecar (on-demand)"),
        )
}

fn render_more_tools_view(app: &HarnessApp, theme: &HarnessTheme) -> impl IntoElement {
    let tools = [
        ("Rust Agent Runtime", app.runtime_status.clone()),
        ("Workspace Tools", "list_dir, read_file, write_file, edit_file, grep_search, run_bash".into()),
        ("SQLite FTS5", "Full-text search across all session transcripts".into()),
        ("Approval Policy", "Read Only / Workspace Write / Full access enforcement".into()),
    ];
    div()
        .flex_1()
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .children(tools.into_iter().map(|(k, v)| {
            div()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(theme.border_subtle)
                .bg(theme.table_header_bg)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(k),
                )
                .child(div().text_xs().text_color(theme.text_muted).child(v))
        }))
}
