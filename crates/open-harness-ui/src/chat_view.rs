use crate::composer::render_composer;
use crate::icons::{dots_icon, dsh_icon, plus_icon, right_panel_icon, sidebar_icon};
use crate::state::{ActiveSection, HarnessApp};
use crate::theme::HarnessTheme;
use crate::trajectory::render_trajectory;
use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use open_harness_core::{ContentBlock, Message, MessageRole, Session, SessionTab};

pub fn render_main_pane(
    app: &HarnessApp,
    session: &Session,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(theme.main_bg)
        // Top Header Bar (with macOS traffic-light clearance when sidebar is collapsed!)
        .child(
            div()
                .h(px(44.0))
                .pr_5()
                .when(app.sidebar_visible, |d| d.pl_5())
                .when(!app.sidebar_visible, |d| d.pl(px(84.0)))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .when(!app.sidebar_visible, |d| {
                            d.child(
                                div()
                                    .id("open-sidebar-btn")
                                    .size(px(28.0))
                                    .rounded_md()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.hover_bg))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sidebar_visible = true;
                                        cx.notify();
                                    }))
                                    .child(sidebar_icon(theme.text_secondary)),
                            )
                        })
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(match app.active_section {
                                    ActiveSection::Session => session.title.clone(),
                                    ActiveSection::Plugins => "Plugins & Extensions".into(),
                                    ActiveSection::Automation => "Automation Tasks".into(),
                                    ActiveSection::Settings => "Providers & Settings".into(),
                                }),
                        )
                        .when(app.active_section == ActiveSection::Session, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(format!("☁ {} · {}", session.mode.label(), app.dsh_status)),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("header-more-btn")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .child(dots_icon(theme.text_secondary)),
                        )
                        .child(
                            div()
                                .id("header-panel-btn")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_tab = if this.active_tab == SessionTab::Chat {
                                        SessionTab::Trajectory
                                    } else {
                                        SessionTab::Chat
                                    };
                                    cx.notify();
                                }))
                                .child(right_panel_icon(theme.text_secondary)),
                        )
                        .child(
                            div()
                                .id("header-new-sess")
                                .size(px(28.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.create_new_session();
                                    cx.notify();
                                }))
                                .child(plus_icon(theme.text_secondary)),
                        ),
                ),
        )
        // Non-session sections (Plugins / Automation / Settings)
        .when(app.active_section != ActiveSection::Session, |pane| {
            pane.child(render_section_view(app, theme, cx))
        })
        // Session View (Chat / Trajectory + Approvals + Composer)
        .when(app.active_section == ActiveSection::Session, |pane| {
            pane
                // Sub-tabs: Chat | Trajectory | ...
                .child(
                    div()
                        .px_5()
                        .border_b_1()
                        .border_color(theme.border_subtle)
                        .flex()
                        .items_center()
                        .gap_5()
                        .child(tab_item(
                            "tab-chat",
                            "Chat",
                            app.active_tab == SessionTab::Chat,
                            SessionTab::Chat,
                            theme,
                            cx,
                        ))
                        .child(tab_item(
                            "tab-trajectory",
                            "Trajectory",
                            app.active_tab == SessionTab::Trajectory,
                            SessionTab::Trajectory,
                            theme,
                            cx,
                        ))
                        .child(div().text_xs().text_color(theme.text_muted).pb_2().child("⋯")),
                )
                // Main Body: Chat (centered 820px) OR Trajectory (full-width split timeline + inspector)
                .when(app.active_tab == SessionTab::Chat, |pane| {
                    let mut rendered = Vec::with_capacity(session.messages.len());
                    for m in &session.messages {
                        rendered.push(render_message(app, m, theme, cx));
                    }
                    pane.child(
                        div()
                            .id("chat-scroll-area")
                            .track_scroll(&app.chat_scroll_handle)
                            .flex_1()
                            .min_w_0()
                            .w_full()
                            .overflow_y_scroll()
                            .px_6()
                            .py_4()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(820.0))
                                    .mx_auto()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_6()
                                    .when(session.messages.is_empty(), |empty| {
                                        empty.child(
                                            div()
                                                .py_12()
                                                .text_sm()
                                                .text_color(theme.text_muted)
                                                .child("Start a conversation or run a task with any configured model."),
                                        )
                                    })
                                    .children(rendered)
                                    .when(app.is_generating, |col| {
                                        col.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .py_2()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .child(dsh_icon(
                                                    "loading-outline",
                                                    14.0,
                                                    theme.accent_blue,
                                                ))
                                                .child("Generating response..."),
                                        )
                                    }),
                            ),
                    )
                })
                .when(app.active_tab == SessionTab::Trajectory, |pane| {
                    pane.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .child(render_trajectory(app, &session.trajectory, theme, cx)),
                    )
                })
                // Pending dsh Approval Banner
                .when_some(app.pending_approval.clone(), |pane, pending| {
                    pane.child(
                        div()
                            .mx_6()
                            .mb_2()
                            .p_3()
                            .rounded_lg()
                            .bg(theme.table_header_bg)
                            .border_1()
                            .border_color(theme.accent_blue)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(theme.text_primary)
                                    .child(format!(
                                        "Approval required for `{}`{}",
                                        pending.params.tool_name,
                                        pending
                                            .params
                                            .reason
                                            .as_deref()
                                            .map(|r| format!(": {}", r))
                                            .unwrap_or_default()
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("approve-once-btn")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .bg(theme.accent_blue)
                                            .text_xs()
                                            .text_color(gpui::white())
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.resolve_approval("allowed-once", cx);
                                            }))
                                            .child("Allow Once"),
                                    )
                                    .child(
                                        div()
                                            .id("reject-approval-btn")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(theme.border_strong)
                                            .text_xs()
                                            .text_color(theme.text_secondary)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.resolve_approval("rejected", cx);
                                            }))
                                            .child("Reject"),
                                    ),
                            ),
                    )
                })
                // Pending dsh User Question Banner
                .when_some(app.pending_question.clone(), |pane, pq| {
                    let q_text = pq
                        .params
                        .questions
                        .first()
                        .map(|q| q.question.clone())
                        .unwrap_or_else(|| "Input requested by agent".into());
                    let options = pq
                        .params
                        .questions
                        .first()
                        .map(|q| q.options.clone())
                        .unwrap_or_default();

                    pane.child(
                        div()
                            .mx_6()
                            .mb_2()
                            .p_3()
                            .rounded_lg()
                            .bg(theme.table_header_bg)
                            .border_1()
                            .border_color(theme.accent_blue)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .child(q_text),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .children(options.into_iter().enumerate().map(|(i, opt)| {
                                        let ans = opt.clone();
                                        div()
                                            .id(gpui::SharedString::from(format!("q-opt-{}", i)))
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .bg(theme.card_bg)
                                            .border_1()
                                            .border_color(theme.border_strong)
                                            .text_xs()
                                            .text_color(theme.text_primary)
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.resolve_question(Some(ans.clone()), cx);
                                            }))
                                            .child(opt)
                                    }))
                                    .child(
                                        div()
                                            .id("q-cancel-btn")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.resolve_question(None, cx);
                                            }))
                                            .child("Dismiss"),
                                    ),
                            ),
                    )
                })
                // Bottom Composer & Telemetry
                .child(render_composer(app, session, theme, cx))
        })
}

fn render_section_view(
    app: &HarnessApp,
    theme: &HarnessTheme,
    _cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    if app.active_section == ActiveSection::Automation {
        return div()
            .id("section-scroll")
            .flex_1()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .gap_5()
            // Top Row: Title + "+ New" black pill button (Screenshot 9)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child("Automation tasks"),
                    )
                    .child(
                        div()
                            .px_3p5()
                            .py_1p5()
                            .rounded_full()
                            .bg(theme.badge_bg)
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(gpui::white())
                            .child(dsh_icon("plus-outline", 13.0, gpui::rgb(0xffffff)))
                            .child("New"),
                    ),
            )
            // Tabs: Enabled | Paused | Ended | All
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .bg(theme.active_item_bg)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.text_primary)
                            .child("Enabled"),
                    )
                    .child(div().px_3().py_1().text_color(theme.text_secondary).child("Paused"))
                    .child(div().px_3().py_1().text_color(theme.text_secondary).child("Ended"))
                    .child(div().px_3().py_1().text_color(theme.text_secondary).child("All")),
            )
            // Search bar
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border_subtle)
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(dsh_icon("search-outline", 14.0, theme.text_muted))
                    .child("Search automation tasks"),
            )
            // Centered Empty State
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(dsh_icon("alarm-clock-outline", 40.0, theme.border_strong))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child("No active automation tasks"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border_subtle)
                            .bg(theme.card_bg)
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.hover_bg))
                            .child("New automation task"),
                    ),
            )
            .into_any_element();
    }

    let cards: Vec<(&str, String)> = match app.active_section {
        ActiveSection::Plugins => vec![
            ("dsh-sdk-jsonrpc-server", format!("Runtime bridge: {}", app.dsh_status)),
            ("mcp", "Model Context Protocol stdio/SSE tool bridge (managed by dsh)".into()),
            ("lsp", "Language Server Protocol diagnostics & symbol lookup".into()),
            ("sandbox", "macOS Seatbelt / Linux bwrap & Landlock process isolation".into()),
        ],
        ActiveSection::Settings => app
            .providers
            .iter()
            .map(|p| {
                let has_key = std::env::var(&p.api_key_env)
                    .map(|v| !v.is_empty())
                    .unwrap_or(false);
                (
                    p.kind.display_name(),
                    format!(
                        "{} · {} ({})",
                        p.base_url,
                        p.api_key_env,
                        if has_key { "configured" } else { "not set" }
                    ),
                )
            })
            .collect(),
        _ => vec![],
    };

    div()
        .id("section-scroll")
        .flex_1()
        .p_6()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_3()
        .children(cards.into_iter().map(|(title, desc)| {
            div()
                .p_4()
                .rounded_lg()
                .border_1()
                .border_color(theme.border_subtle)
                .bg(theme.table_header_bg)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .child(desc),
                )
        }))
        .into_any_element()
}

fn tab_item(
    id: &'static str,
    label: &'static str,
    active: bool,
    tab: SessionTab,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .pb_2()
        .cursor_pointer()
        .border_b_2()
        .border_color(if active {
            theme.accent_blue
        } else {
            gpui::rgba(0x00000000)
        })
        .text_xs()
        .font_weight(if active {
            gpui::FontWeight::MEDIUM
        } else {
            gpui::FontWeight::NORMAL
        })
        .text_color(if active {
            theme.text_primary
        } else {
            theme.text_secondary
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.active_tab = tab;
            cx.notify();
        }))
        .child(label)
}

fn render_message(
    app: &HarnessApp,
    msg: &Message,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement + use<> {
    let is_user = msg.role == MessageRole::User;
    let msg_id = msg.id;
    let raw_md = msg.raw_markdown.clone();
    let is_copied = app.copied_msg_id == Some(msg_id);
    let vote = app.feedback.get(&msg_id).copied().unwrap_or(0);

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .when(is_user, |d| {
            d.p_3()
                .rounded_lg()
                .bg(theme.sidebar_bg)
                .border_1()
                .border_color(theme.border_subtle)
        })
        .children(msg.blocks.iter().map(|b| render_block(b, theme)))
        .when(!is_user, |d| {
            d.child(
                div()
                    .pt_2()
                    .flex()
                    .items_center()
                    .gap_4()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("copy-{}", msg_id)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1()
                            .hover(|s| s.text_color(theme.text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_message(msg_id, raw_md.clone(), cx);
                            }))
                            .child(dsh_icon(
                                if is_copied {
                                    "check-outline"
                                } else {
                                    "copy-outline"
                                },
                                14.0,
                                theme.text_secondary,
                            )),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("up-{}", msg_id)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_feedback(msg_id, 1, cx);
                            }))
                            .child(dsh_icon(
                                if vote == 1 { "like-fill" } else { "like-outline" },
                                14.0,
                                if vote == 1 {
                                    theme.accent_blue
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("down-{}", msg_id)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_feedback(msg_id, -1, cx);
                            }))
                            .child(dsh_icon(
                                if vote == -1 {
                                    "dislike-fill"
                                } else {
                                    "dislike-outline"
                                },
                                14.0,
                                if vote == -1 {
                                    theme.accent_blue
                                } else {
                                    theme.text_secondary
                                },
                            )),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("fork-{}", msg_id)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.fork_session_at(msg_id, cx);
                            }))
                            .child(dsh_icon("branch-outline", 14.0, theme.text_secondary)),
                    )
                    .when_some(msg.usage_tokens, |row, toks| {
                        row.child(format!(
                            "⛁ Usage {}K tok  {}",
                            toks / 1000,
                            msg.elapsed_label.as_deref().unwrap_or("00:01")
                        ))
                    }),
            )
        })
}

fn render_block(block: &ContentBlock, theme: &HarnessTheme) -> impl IntoElement {
    match block {
        ContentBlock::Heading { text, .. } => div()
            .pt_2()
            .text_base()
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme.text_primary)
            .child(text.clone()),
        ContentBlock::Paragraph(text) => div()
            .w_full()
            .min_w_0()
            .text_sm()
            .text_color(theme.text_primary)
            .child(text.clone()),
        ContentBlock::BulletList(items) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1p5()
            .pl_4()
            .children(items.iter().map(|item| {
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme.text_primary)
                    .child(format!("• {}", item))
            })),
        ContentBlock::NumberedList(items) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .pl_4()
            .children(items.iter().enumerate().map(|(i, item)| {
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme.text_primary)
                    .child(format!("{}. {}", i + 1, item))
            })),
        ContentBlock::CodeBlock { language, code } => div()
            .w_full()
            .min_w_0()
            .p_3()
            .rounded_lg()
            .bg(theme.code_bg)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child(language.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_primary)
                    .child(code.clone()),
            ),
        ContentBlock::Table { headers, rows } => div()
            .w_full()
            .min_w_0()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_subtle)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .bg(theme.table_header_bg)
                    .border_b_1()
                    .border_color(theme.border_subtle)
                    .children(headers.iter().map(|h| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(h.clone())
                    })),
            )
            .children(rows.iter().enumerate().map(|(row_idx, row)| {
                let is_last = row_idx + 1 == rows.len();
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .when(!is_last, |d| {
                        d.border_b_1().border_color(theme.border_subtle)
                    })
                    .children(row.iter().map(|cell| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(theme.text_secondary)
                            .child(cell.clone())
                    }))
            })),
    }
}
