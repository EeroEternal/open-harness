use crate::composer::render_composer;
use crate::icons::dsh_icon;
use crate::overlay::ActiveOverlay;
use crate::state::HarnessApp;
use crate::theme::HarnessTheme;
use gpui::{
    Context, FontWeight, IntoElement, MouseButton, ParentElement, Styled, deferred, div,
    prelude::*, px,
};
use open_harness_core::Session;

pub fn render_new_session_view(
    app: &HarnessApp,
    session: &Session,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let active_ws_name = app
        .workspaces
        .iter()
        .find(|w| w.id == app.active_workspace_id)
        .map(|w| w.name.clone())
        .unwrap_or_else(|| "Select project".into());

    let mode_label = if app.agent_teamwork_enabled {
        "Agent teamwork"
    } else if app.plan_mode {
        "Plan mode"
    } else {
        "Standard mode"
    };

    let ws_open = app.overlay == ActiveOverlay::NewSessionWorkspaceMenu;
    let mode_open = app.overlay == ActiveOverlay::SessionModeMenu;

    div()
        .flex_1()
        .min_w_0()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .pb(px(64.0))
        // Hero Header: Icon + "Into the Unknown" + "Preview" badge
        .child(
            div()
                .mb_6()
                .flex()
                .items_center()
                .justify_center()
                .gap_2p5()
                .child(dsh_icon("sparkle", 24.0, theme.text_primary))
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Into the Unknown"),
                )
                .child(
                    div()
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(theme.user_bg)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.accent_blue)
                        .child("Preview"),
                ),
        )
        // Context Selector Row directly above the Composer Card
        .child(
            div()
                .relative()
                .w_full()
                .max_w(px(820.0))
                .px_6()
                .mb_1()
                .flex()
                .items_center()
                .gap_3()
                // Project directory / Workspace selector
                .child(
                    div()
                        .id("new-session-workspace-btn")
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .when(ws_open, |d| d.bg(theme.hover_bg))
                        .hover(|s| s.bg(theme.hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.overlay
                                .toggle(ActiveOverlay::NewSessionWorkspaceMenu);
                            cx.notify();
                        }))
                        .child(dsh_icon("folder-open-outline", 15.0, theme.text_primary))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(active_ws_name),
                        )
                        .child(dsh_icon("chevron-down-outline", 12.0, theme.text_muted)),
                )
                // Execution / Session Mode selector
                .child(
                    div()
                        .id("new-session-mode-btn")
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .when(mode_open, |d| d.bg(theme.hover_bg))
                        .hover(|s| s.bg(theme.hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.overlay.toggle(ActiveOverlay::SessionModeMenu);
                            cx.notify();
                        }))
                        .child(dsh_icon("agent-preset-outline", 15.0, theme.text_primary))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(mode_label),
                        )
                        .child(dsh_icon("chevron-down-outline", 12.0, theme.text_muted)),
                )
                // Workspace Selector Dropdown Popover
                .when(ws_open, |bar| {
                    let active_id = app.active_workspace_id;
                    let mut ws_rows = Vec::with_capacity(app.workspaces.len());
                    for (idx, ws) in app.workspaces.iter().enumerate() {
                        let ws_id = ws.id;
                        let name = ws.name.clone();
                        let root_path = ws.root_path.clone();
                        let is_active = ws_id == active_id;
                        ws_rows.push(
                            div()
                                .id(("ns-ws-item", idx))
                                .px_2p5()
                                .py_1p5()
                                .rounded_lg()
                                .cursor_pointer()
                                .when(is_active, |d| d.bg(theme.active_item_bg))
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.move_empty_session_to_workspace(ws_id);
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(dsh_icon(
                                            "folder-open-outline",
                                            14.0,
                                            theme.text_secondary,
                                        ))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.text_primary)
                                                        .truncate()
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.text_muted)
                                                        .truncate()
                                                        .child(root_path),
                                                ),
                                        ),
                                )
                                .when(is_active, |d| {
                                    d.child(dsh_icon("check-outline", 13.0, theme.accent_blue))
                                }),
                        );
                    }
                    bar.child(
                        deferred(
                            div()
                                .id("new-session-workspace-popover")
                                .absolute()
                                .left(px(24.0))
                                .top(px(34.0))
                                .w(px(300.0))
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
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_muted)
                                        .child("Project directory"),
                                )
                                .child(
                                    div()
                                        .id("new-session-ws-list")
                                        .max_h(px(220.0))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .children(ws_rows),
                                )
                                .child(div().h(px(1.0)).my_1().bg(theme.border_subtle))
                                .child(
                                    div()
                                        .id("ns-choose-folder-btn")
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.pick_workspace_folder(cx);
                                        }))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(dsh_icon(
                                            "plus-outline",
                                            14.0,
                                            theme.accent_blue,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.accent_blue)
                                                .child("Choose project folder..."),
                                        ),
                                ),
                        )
                        .with_priority(90),
                    )
                })
                // Session Mode Dropdown Popover
                .when(mode_open, |bar| {
                    let is_standard = !app.agent_teamwork_enabled && !app.plan_mode;
                    let is_teamwork = app.agent_teamwork_enabled;
                    let is_plan = app.plan_mode && !app.agent_teamwork_enabled;
                    bar.child(
                        deferred(
                            div()
                                .id("new-session-mode-popover")
                                .absolute()
                                .left(px(140.0))
                                .top(px(34.0))
                                .w(px(260.0))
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
                                .child(mode_option(
                                    "ns-mode-standard",
                                    "Standard mode",
                                    "Direct single-agent coding loop",
                                    is_standard,
                                    theme,
                                    cx,
                                    |this| {
                                        this.agent_teamwork_enabled = false;
                                        this.plan_mode = false;
                                    },
                                ))
                                .child(mode_option(
                                    "ns-mode-teamwork",
                                    "Agent teamwork",
                                    "Multi-step collaborative agent workflow",
                                    is_teamwork,
                                    theme,
                                    cx,
                                    |this| {
                                        this.agent_teamwork_enabled = true;
                                        this.plan_mode = false;
                                    },
                                ))
                                .child(mode_option(
                                    "ns-mode-plan",
                                    "Plan mode",
                                    "Draft a plan before modifying files",
                                    is_plan,
                                    theme,
                                    cx,
                                    |this| {
                                        this.plan_mode = true;
                                        this.agent_teamwork_enabled = false;
                                    },
                                )),
                        )
                        .with_priority(90),
                    )
                }),
        )
        // Composer directly beneath the selector row
        .child(render_composer(app, session, theme, cx))
}

fn mode_option(
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    active: bool,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
    apply: impl Fn(&mut HarnessApp) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1p5()
        .rounded_lg()
        .cursor_pointer()
        .when(active, |d| d.bg(theme.active_item_bg))
        .hover(|s| s.bg(theme.hover_bg))
        .on_click(cx.listener(move |this, _, _, cx| {
            apply(this);
            this.overlay.close();
            cx.notify();
        }))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child(title),
                )
                .child(div().text_xs().text_color(theme.text_muted).child(desc)),
        )
        .when(active, |d| {
            d.child(dsh_icon("check-outline", 13.0, theme.accent_blue))
        })
}
