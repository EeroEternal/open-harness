use crate::icons::dsh_icon;
use crate::overlay::InputFocus;
use crate::state::HarnessApp;
use crate::theme::HarnessTheme;
use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use open_harness_core::TrajectoryStep;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Summary,
    Payload,
    Result,
    Schema,
    Timing,
}

pub fn render_trajectory(
    app: &HarnessApp,
    steps: &[TrajectoryStep],
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let tq = app.trajectory_query.trim().to_lowercase();
    let mut filtered_steps: Vec<&TrajectoryStep> = steps
        .iter()
        .filter(|s| {
            let kind_ok = match s.kind.as_str() {
                "USER" => app.traj_show_turns,
                "TOOL" => app.traj_show_calls,
                "ASSISTANT" => app.traj_show_subcalls,
                _ => true,
            };
            let query_ok = tq.is_empty()
                || s.tool_name.to_lowercase().contains(&tq)
                || s.kind.to_lowercase().contains(&tq)
                || s.summary.to_lowercase().contains(&tq);
            kind_ok && query_ok
        })
        .collect();
    if app.traj_sort_duration {
        filtered_steps.sort_by(|a, b| b.duration_ms.cmp(&a.duration_ms));
    }
    let search_focused = app.input_focus == InputFocus::TrajectorySearch;
    let selected_step = app
        .selected_trajectory_step
        .and_then(|idx| steps.iter().find(|s| s.step_index == idx));

    div()
        .w_full()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        // Top Trajectory Filter Toolbar (Duration | Turns | Calls | Subcalls | Search)
        .child(
            div()
                .px_5()
                .py_2()
                .border_b_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .id("traj-flt-dur")
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .cursor_pointer()
                                .when(app.traj_sort_duration, |d| {
                                    d.bg(theme.active_item_bg).text_color(theme.text_primary)
                                })
                                .when(!app.traj_sort_duration, |d| {
                                    d.text_color(theme.text_secondary)
                                        .hover(|s| s.bg(theme.hover_bg))
                                })
                                .flex()
                                .items_center()
                                .gap_1()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.traj_sort_duration = !this.traj_sort_duration;
                                    cx.notify();
                                }))
                                .child(dsh_icon("clock-outline", 13.0, theme.text_secondary))
                                .child("Duration"),
                        )
                        .child(traj_toggle_btn(
                            "traj-flt-turns",
                            "Turns",
                            app.traj_show_turns,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.traj_show_turns = !this.traj_show_turns;
                                cx.notify();
                            }),
                        ))
                        .child(traj_toggle_btn(
                            "traj-flt-calls",
                            "Calls",
                            app.traj_show_calls,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.traj_show_calls = !this.traj_show_calls;
                                cx.notify();
                            }),
                        ))
                        .child(traj_toggle_btn(
                            "traj-flt-sub",
                            "Subcalls",
                            app.traj_show_subcalls,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.traj_show_subcalls = !this.traj_show_subcalls;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .id("traj-search-box")
                        .w(px(190.0))
                        .px_2p5()
                        .py_1()
                        .rounded_md()
                        .bg(theme.sidebar_bg)
                        .border_1()
                        .border_color(if search_focused {
                            theme.accent_blue
                        } else {
                            theme.border_subtle
                        })
                        .cursor_text()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(if app.trajectory_query.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.focus(&this.focus_handle);
                            this.input_focus = InputFocus::TrajectorySearch;
                            cx.notify();
                        }))
                        .child(dsh_icon("search-outline", 13.0, theme.text_muted))
                        .child(if app.trajectory_query.is_empty() {
                            if search_focused {
                                "|".to_string()
                            } else {
                                "Search".to_string()
                            }
                        } else if search_focused {
                            format!("{}|", app.trajectory_query)
                        } else {
                            app.trajectory_query.clone()
                        }),
                ),
        )
        // Swimlane Timeline Strip (Input / Model / Tools)
        .child(
            div()
                .px_5()
                .py_2()
                .border_b_1()
                .border_color(theme.border_subtle)
                .bg(theme.table_header_bg)
                .flex()
                .flex_col()
                .gap_1()
                .child(swimlane_row("Input", "USER", steps, theme.user_fg, theme, app, cx))
                .child(swimlane_row(
                    "Model",
                    "ASSISTANT",
                    steps,
                    theme.assistant_fg,
                    theme,
                    app,
                    cx,
                ))
                .child(swimlane_row("Tools", "TOOL", steps, theme.tool_fg, theme, app, cx)),
        )
        // Main Split: Left Event List + Right Inspector Drawer
        .child(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                // Left Event List
                .child(
                    div()
                        .id("traj-list-scroll")
                        .flex_1()
                        .min_w_0()
                        .overflow_y_scroll()
                        .py_2()
                        .when(filtered_steps.is_empty(), |d| {
                            d.child(
                                div()
                                    .p_6()
                                    .text_sm()
                                    .text_color(theme.text_muted)
                                    .child("No matching trajectory steps."),
                            )
                        })
                        .children(filtered_steps.into_iter().map(|step| {
                            let step_idx = step.step_index;
                            let is_selected = app.selected_trajectory_step == Some(step_idx);
                            let (badge_bg, badge_fg) = match step.kind.as_str() {
                                "USER" => (theme.user_bg, theme.user_fg),
                                "ASSISTANT" => (theme.assistant_bg, theme.assistant_fg),
                                _ => (theme.tool_bg, theme.tool_fg),
                            };

                            div()
                                .id(gpui::SharedString::from(format!("traj-step-{}", step_idx)))
                                .px_4()
                                .py_1p5()
                                .cursor_pointer()
                                .when(is_selected, |d| d.bg(theme.active_item_bg))
                                .when(!is_selected, |d| d.hover(|s| s.bg(theme.hover_bg)))
                                .flex()
                                .items_center()
                                .gap_3()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_trajectory_step = Some(step_idx);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(px(74.0))
                                        .flex_shrink_0()
                                        .flex()
                                        .justify_end()
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(badge_bg)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(badge_fg)
                                                .child(step.kind.clone()),
                                        ),
                                )
                                .when(step.kind == "TOOL", |row| {
                                    row.child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(theme.text_primary)
                                            .child(step.tool_name.clone()),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .text_color(theme.text_secondary)
                                        .child(step.summary.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child(format!("{} ms", step.duration_ms)),
                                )
                        })),
                )
                // Right Inspector Drawer (opens when a step is selected)
                .when_some(selected_step, |split, step| {
                    split.child(render_inspector_drawer(app, step, theme, cx))
                }),
        )
}

fn traj_toggle_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    theme: &HarnessTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded_md()
        .cursor_pointer()
        .when(active, |d| {
            d.bg(theme.active_item_bg).text_color(theme.text_primary)
        })
        .when(!active, |d| {
            d.text_color(theme.text_muted)
                .hover(|s| s.bg(theme.hover_bg))
        })
        .on_click(on_click)
        .child(label)
}

fn swimlane_row(
    label: &'static str,
    kind: &'static str,
    steps: &[TrajectoryStep],
    color: gpui::Rgba,
    theme: &HarnessTheme,
    app: &HarnessApp,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(42.0))
                .text_xs()
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap_1()
                .children(steps.iter().map(|s| {
                    let is_match = s.kind == kind;
                    let idx = s.step_index;
                    let selected = app.selected_trajectory_step == Some(idx);
                    div()
                        .id(gpui::SharedString::from(format!("swim-{}-{}", kind, idx)))
                        .h(px(10.0))
                        .w(px(28.0))
                        .rounded_xs()
                        .when(is_match, |b| {
                            b.bg(color)
                                .cursor_pointer()
                                .when(selected, |d| d.border_1().border_color(theme.accent_blue))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_trajectory_step = Some(idx);
                                    cx.notify();
                                }))
                        })
                })),
        )
}

fn render_inspector_drawer(
    app: &HarnessApp,
    step: &TrajectoryStep,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let (badge_bg, badge_fg) = match step.kind.as_str() {
        "USER" => (theme.user_bg, theme.user_fg),
        "ASSISTANT" => (theme.assistant_bg, theme.assistant_fg),
        _ => (theme.tool_bg, theme.tool_fg),
    };

    div()
        .w(px(360.0))
        .flex_shrink_0()
        .h_full()
        .border_l_1()
        .border_color(theme.border_subtle)
        .bg(theme.main_bg)
        .flex()
        .flex_col()
        // Header: TOOL Turn 1 · Step 3  [×]
        .child(
            div()
                .px_4()
                .py_3()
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
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(badge_bg)
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(badge_fg)
                                .child(step.kind.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child(format!("Turn {} · Step {}", step.turn, step.step_index)),
                        ),
                )
                .child(
                    div()
                        .id("close-inspector-btn")
                        .px_1p5()
                        .py_0p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover_bg))
                        .text_sm()
                        .text_color(theme.text_secondary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.selected_trajectory_step = None;
                            cx.notify();
                        }))
                        .child(dsh_icon("close-outline", 14.0, theme.text_secondary)),
                ),
        )
        // Inspector Sub-tabs
        .child(
            div()
                .px_4()
                .border_b_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .gap_3()
                .child(inspector_tab("ins-sum", "Summary", app.inspector_tab == InspectorTab::Summary, InspectorTab::Summary, theme, cx))
                .child(inspector_tab("ins-pay", "Payload", app.inspector_tab == InspectorTab::Payload, InspectorTab::Payload, theme, cx))
                .child(inspector_tab("ins-res", "Result", app.inspector_tab == InspectorTab::Result, InspectorTab::Result, theme, cx))
                .child(inspector_tab("ins-sch", "Schema", app.inspector_tab == InspectorTab::Schema, InspectorTab::Schema, theme, cx))
                .child(inspector_tab("ins-tim", "Timing", app.inspector_tab == InspectorTab::Timing, InspectorTab::Timing, theme, cx)),
        )
        // Inspector Body
        .child(
            div()
                .id("inspector-scroll")
                .flex_1()
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(kv_row("Status", &step.status, theme))
                        .child(kv_row("Tool", &step.tool_name, theme))
                        .child(kv_row("Started", &step.started_at, theme))
                        .child(kv_row("Duration", &format!("{} ms", step.duration_ms), theme))
                        .child(kv_row("Tokens", &format!("{} tok", step.tokens), theme)),
                )
                .when(
                    app.inspector_tab == InspectorTab::Summary
                        || app.inspector_tab == InspectorTab::Payload,
                    |d| {
                        d.child(inspector_block("Payload", &step.payload_json, theme))
                    },
                )
                .when(
                    app.inspector_tab == InspectorTab::Summary
                        || app.inspector_tab == InspectorTab::Result,
                    |d| {
                        d.child(inspector_block("Result", &step.result_preview, theme))
                    },
                )
                .when(
                    app.inspector_tab == InspectorTab::Summary
                        || app.inspector_tab == InspectorTab::Schema,
                    |d| {
                        d.child(inspector_block("Schema", &step.schema_desc, theme))
                    },
                ),
        )
}

fn inspector_tab(
    id: &'static str,
    label: &'static str,
    active: bool,
    tab: InspectorTab,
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
        .text_color(if active {
            theme.accent_blue
        } else {
            theme.text_secondary
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.inspector_tab = tab;
            cx.notify();
        }))
        .child(label)
}

fn kv_row(k: &str, v: &str, theme: &HarnessTheme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .text_xs()
        .child(div().w(px(72.0)).text_color(theme.text_muted).child(k.to_string()))
        .child(div().text_color(theme.text_primary).child(v.to_string()))
}

fn inspector_block(title: &str, content: &str, theme: &HarnessTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child(format!("{} ›", title)),
        )
        .child(
            div()
                .p_2p5()
                .rounded_lg()
                .bg(theme.code_bg)
                .text_xs()
                .text_color(theme.text_primary)
                .child(if content.is_empty() {
                    "(empty)".to_string()
                } else {
                    content.to_string()
                }),
        )
}
