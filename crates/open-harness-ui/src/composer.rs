use crate::icons::{dsh_icon, plus_icon, shield_icon};
use crate::state::HarnessApp;
use crate::theme::HarnessTheme;
use gpui::{
    Context, IntoElement, MouseButton, ParentElement, Styled, deferred, div, prelude::*, px,
};
use open_harness_core::{AccessMode, Session};

const SLASH_COMMANDS: &[(&str, &str)] = &[
    ("/help", "Show available Harness commands"),
    ("/clear", "Clear current session messages"),
    ("/compact", "Compact conversation context"),
    ("/plan", "Enter collaborative planning mode"),
    ("/review", "Review workspace diff"),
];

const ACCESS_MODES: &[(AccessMode, &str, &str)] = &[
    (AccessMode::ReadOnly, "Read Only", "✓"),
    (AccessMode::Standard, "Workspace Write", "≡"),
    (AccessMode::FullAccess, "Full access", "!"),
];

pub fn render_composer(
    app: &HarnessApp,
    session: &Session,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let active_model_name = app
        .models
        .iter()
        .find(|m| m.id == session.model_id)
        .map(|m| m.display_name.clone())
        .unwrap_or_else(|| session.model_id.clone());

    let mode_label = session.mode.label();
    let telemetry = &session.telemetry;
    let has_text = !app.composer_text.trim().is_empty();
    let show_slash = app.composer_text.starts_with('/') && !app.composer_text.contains(' ');

    let cursor_pos = app.cursor_pos.min(app.composer_text.len());
    let (before_cursor, after_cursor) = if app.composer_text.is_char_boundary(cursor_pos) {
        app.composer_text.split_at(cursor_pos)
    } else {
        (app.composer_text.as_str(), "")
    };

    div()
        .w_full()
        .min_w_0()
        .px_6()
        .pb_3()
        .pt_2()
        .flex()
        .justify_center()
        .child(
            div()
                .relative()
                .w_full()
                .max_w(px(820.0))
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                // Rounded Composer Card (painted FIRST so deferred popovers always sit ON TOP)
                .child(
                    div()
                        .w_full()
                        .rounded_xl()
                        .bg(theme.card_bg)
                        .border_1()
                        .border_color(theme.border_strong)
                        .shadow_sm()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_3()
                        // Input area
                        .child(
                            div()
                                .id("composer-input-area")
                                .min_h(px(36.0))
                                .w_full()
                                .min_w_0()
                                .cursor_text()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    window.focus(&this.focus_handle);
                                    this.close_popovers();
                                    this.cursor_visible = true;
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .text_sm()
                                .when(app.composer_text.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .w(px(1.5))
                                            .h(px(16.0))
                                            .mr_0p5()
                                            .bg(if app.cursor_visible {
                                                theme.accent_blue
                                            } else {
                                                gpui::rgba(0x00000000)
                                            }),
                                    )
                                    .child(
                                        div().text_color(theme.text_muted).child(
                                            "Message or run a task, / commands, @ files or sessions",
                                        ),
                                    )
                                })
                                .when(!app.composer_text.is_empty(), |d| {
                                    d.when(!before_cursor.is_empty(), |row| {
                                        row.child(
                                            div()
                                                .text_color(theme.text_primary)
                                                .child(before_cursor.to_string()),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(1.5))
                                            .h(px(16.0))
                                            .bg(if app.cursor_visible {
                                                theme.accent_blue
                                            } else {
                                                gpui::rgba(0x00000000)
                                            }),
                                    )
                                    .when(!after_cursor.is_empty(), |row| {
                                        row.child(
                                            div()
                                                .text_color(theme.text_primary)
                                                .child(after_cursor.to_string()),
                                        )
                                    })
                                }),
                        )
                        // Bottom Controls inside Input Card
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("attach-btn")
                                                .size(px(30.0))
                                                .rounded_full()
                                                .bg(theme.sidebar_bg)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.hover_bg))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(ws) = this.active_workspace() {
                                                        let p = ws.root_path.clone();
                                                        this.insert_composer_str(&format!(
                                                            "@{} ",
                                                            p
                                                        ));
                                                        cx.notify();
                                                    }
                                                }))
                                                .child(plus_icon(theme.text_primary)),
                                        )
                                        .child(
                                            div()
                                                .id("mode-selector-btn")
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .when(app.mode_dropdown_open, |d| {
                                                    d.bg(theme.hover_bg)
                                                })
                                                .when(!app.mode_dropdown_open, |d| {
                                                    d.hover(|s| s.bg(theme.hover_bg))
                                                })
                                                .text_xs()
                                                .text_color(theme.text_secondary)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let next = !this.mode_dropdown_open;
                                                    this.close_popovers();
                                                    this.mode_dropdown_open = next;
                                                    cx.notify();
                                                }))
                                                .child(shield_icon(
                                                    theme.text_secondary,
                                                    match session.mode {
                                                        AccessMode::ReadOnly => "✓",
                                                        AccessMode::Standard => "≡",
                                                        AccessMode::FullAccess => "!",
                                                    },
                                                ))
                                                .child(mode_label)
                                                .child(dsh_icon(
                                                    if app.mode_dropdown_open {
                                                        "chevron-up-outline"
                                                    } else {
                                                        "chevron-down-outline"
                                                    },
                                                    13.0,
                                                    theme.text_muted,
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("model-selector-btn")
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .when(app.model_dropdown_open, |d| {
                                                    d.bg(theme.hover_bg)
                                                })
                                                .when(!app.model_dropdown_open, |d| {
                                                    d.hover(|s| s.bg(theme.hover_bg))
                                                })
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(theme.text_secondary)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let next = !this.model_dropdown_open;
                                                    this.close_popovers();
                                                    this.model_dropdown_open = next;
                                                    cx.notify();
                                                }))
                                                .child(active_model_name)
                                                .child(dsh_icon(
                                                    if app.model_dropdown_open {
                                                        "chevron-up-outline"
                                                    } else {
                                                        "chevron-down-outline"
                                                    },
                                                    13.0,
                                                    theme.text_muted,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id("send-btn")
                                                .size(px(30.0))
                                                .rounded_full()
                                                .bg(if has_text {
                                                    theme.accent_blue
                                                } else {
                                                    theme.accent_blue_soft
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.submit_composer(cx);
                                                }))
                                                .child(dsh_icon(
                                                    "send-outline",
                                                    15.0,
                                                    gpui::rgb(0xffffff),
                                                )),
                                        ),
                                ),
                        ),
                )
                // Bottom Telemetry Bar (official gauge & database SVGs + context ring)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_4()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(dsh_icon("gauge-outline", 13.0, theme.text_muted))
                                .child(format!(
                                    "{} turns {} steps · {:.0} tok/s",
                                    telemetry.turns, telemetry.steps, telemetry.tokens_per_sec
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(dsh_icon("database-outline", 13.0, theme.text_muted))
                                .child(format!(
                                    "{} · Cache hit {}%",
                                    telemetry.total_tokens_label, telemetry.cache_hit_percent
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .size(px(12.0))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(if telemetry.context_used_percent > 0 {
                                            theme.accent_blue
                                        } else {
                                            theme.border_strong
                                        }),
                                )
                                .child(format!("{}%", telemetry.context_used_percent)),
                        ),
                )
                // DEFERRED FLOATING POPOVERS (ALWAYS ON TOP, ZERO OCCLUSION!)
                .when(show_slash, |col| {
                    let filter = app.composer_text.to_lowercase();
                    let matches: Vec<_> = SLASH_COMMANDS
                        .iter()
                        .filter(|(cmd, _)| cmd.starts_with(&filter))
                        .collect();
                    col.when(!matches.is_empty(), |c| {
                        c.child(
                            deferred(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom(px(128.0))
                                    .p_1p5()
                                    .rounded_xl()
                                    .bg(theme.card_bg)
                                    .border_1()
                                    .border_color(theme.border_strong)
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .children(matches.into_iter().map(|(cmd, desc)| {
                                        let cmd_str = (*cmd).to_string();
                                        div()
                                            .id(gpui::SharedString::from(format!("slash-{}", cmd)))
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme.hover_bg))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_xs()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.composer_text = format!("{} ", cmd_str);
                                                this.cursor_pos = this.composer_text.len();
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(theme.accent_blue)
                                                    .child(*cmd),
                                            )
                                            .child(div().text_color(theme.text_muted).child(*desc))
                                    })),
                            )
                            .with_priority(10),
                        )
                    })
                })
                .when(app.mode_dropdown_open, |col| {
                    col.child(
                        deferred(
                            div()
                                .absolute()
                                .left(px(40.0))
                                .bottom(px(74.0))
                                .w(px(204.0))
                                .p_1p5()
                                .rounded_xl()
                                .bg(theme.card_bg)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .children(ACCESS_MODES.iter().map(|(mode, title, glyph)| {
                                    let target_mode = *mode;
                                    let is_selected = session.mode == target_mode;
                                    div()
                                        .id(gpui::SharedString::from(format!("mode-opt-{}", title)))
                                        .w_full()
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .when(is_selected, |d| d.bg(theme.sidebar_bg))
                                        .when(!is_selected, |d| d.hover(|s| s.bg(theme.hover_bg)))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_active_mode(target_mode);
                                            this.mode_dropdown_open = false;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(shield_icon(theme.text_primary, glyph))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(theme.text_primary)
                                                        .child(*title),
                                                ),
                                        )
                                        .when(is_selected, |d| {
                                            d.child(dsh_icon(
                                                "check-outline",
                                                14.0,
                                                theme.text_primary,
                                            ))
                                        })
                                })),
                        )
                        .with_priority(10),
                    )
                })
                .when(app.model_dropdown_open, |col| {
                    col.child(
                        deferred(
                            div()
                                .absolute()
                                .right(px(36.0))
                                .bottom(px(74.0))
                                .w(px(270.0))
                                .p_2()
                                .rounded_xl()
                                .bg(theme.card_bg)
                                .border_1()
                                .border_color(theme.border_strong)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .children(app.models.iter().map(|m| {
                                    let mid = m.id.clone();
                                    let is_selected = mid == session.model_id;
                                    div()
                                        .id(gpui::SharedString::from(format!("model-opt-{}", m.id)))
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .when(is_selected, |d| d.bg(theme.active_item_bg))
                                        .when(!is_selected, |d| d.hover(|s| s.bg(theme.hover_bg)))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_model(mid.clone());
                                            this.model_dropdown_open = false;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .w(px(14.0))
                                                        .text_color(theme.accent_blue)
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child(if is_selected { "✓" } else { "" }),
                                                )
                                                .child(
                                                    div()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(theme.text_primary)
                                                        .child(m.display_name.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(theme.sidebar_bg)
                                                .text_color(theme.text_muted)
                                                .child(m.provider_id.clone()),
                                        )
                                }))
                                // Agent teamwork toggle row (matching Screenshot 6)
                                .child(
                                    div()
                                        .mt_1()
                                        .pt_2()
                                        .border_t_1()
                                        .border_color(theme.border_subtle)
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .text_color(theme.text_primary)
                                                .child("Enable agent teamwork")
                                                .child(dsh_icon(
                                                    "info-outline",
                                                    13.0,
                                                    theme.text_muted,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id("teamwork-toggle")
                                                .w(px(34.0))
                                                .h(px(18.0))
                                                .rounded_full()
                                                .p_0p5()
                                                .cursor_pointer()
                                                .bg(if app.agent_teamwork_enabled {
                                                    theme.accent_blue
                                                } else {
                                                    theme.border_strong
                                                })
                                                .flex()
                                                .items_center()
                                                .when(app.agent_teamwork_enabled, |d| {
                                                    d.justify_end()
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.agent_teamwork_enabled =
                                                        !this.agent_teamwork_enabled;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .size(px(14.0))
                                                        .rounded_full()
                                                        .bg(gpui::white()),
                                                ),
                                        ),
                                ),
                        )
                        .with_priority(10),
                    )
                }),
        )
}
