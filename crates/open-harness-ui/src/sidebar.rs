use crate::icons::{dsh_icon, search_icon, sidebar_icon, sliders_icon};
use crate::settings_modal::SettingsTab;
use crate::state::{
    ActiveSection, ArchiveFilter, HarnessApp, WorkspaceGroupBy, WorkspaceOrderBy,
};
use crate::theme::HarnessTheme;
use gpui::{
    Context, IntoElement, MouseButton, ParentElement, Styled, deferred, div, prelude::*, px,
};

pub fn render_sidebar(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let active_session_id = app.active_session_id;
    let query_lower = app.search_query.trim().to_lowercase();

    // Sort workspaces according to OrderBy
    let mut ws_indices: Vec<usize> = (0..app.workspaces.len()).collect();
    if app.ws_order_by == WorkspaceOrderBy::LastUpdated {
        ws_indices.sort_by(|&a, &b| {
            let ta = app.workspaces[a]
                .sessions
                .iter()
                .map(|s| s.updated_at)
                .max();
            let tb = app.workspaces[b]
                .sessions
                .iter()
                .map(|s| s.updated_at)
                .max();
            tb.cmp(&ta)
        });
    }

    div()
        .relative()
        .w(px(260.0))
        .flex_shrink_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.sidebar_bg)
        .border_r_1()
        .border_color(theme.border_subtle)
        .px_3()
        .pb_3()
        // Titlebar row (traffic lights on left, sidebar collapse icon on right — exact DeepSeek Harness alignment!)
        .child(
            div()
                .h(px(40.0))
                .flex()
                .items_center()
                .justify_end()
                .child(
                    div()
                        .id("toggle-sidebar-btn")
                        .size(px(28.0))
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover_bg))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_visible = !this.sidebar_visible;
                            cx.notify();
                        }))
                        .child(sidebar_icon(theme.text_secondary)),
                ),
        )
        // Brand Header
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .mb_3()
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme.text_primary)
                        .child("open-harness"),
                )
                .child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(theme.badge_bg)
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(gpui::white())
                        .child("HARNESS"),
                ),
        )
        // + New Session Button
        .child(
            div()
                .id("new-session-btn")
                .w_full()
                .py_1p5()
                .mb_3()
                .rounded_lg()
                .bg(theme.card_bg)
                .border_1()
                .border_color(theme.border_subtle)
                .shadow_xs()
                .flex()
                .items_center()
                .justify_center()
                .gap_1p5()
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg))
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text_primary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.create_new_session();
                    cx.notify();
                }))
                .child(dsh_icon("new-chat-outline", 15.0, theme.text_primary))
                .child("New Session"),
        )
        // Top Navigation Links
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .mb_4()
                .child(nav_item(
                    "plugins-nav",
                    "plugin-pinwheel-outline",
                    "Plugins",
                    app.active_section == ActiveSection::Plugins,
                    ActiveSection::Plugins,
                    theme,
                    cx,
                ))
                .child(nav_item(
                    "auto-nav",
                    "alarm-clock-outline",
                    "Automation tasks",
                    app.active_section == ActiveSection::Automation,
                    ActiveSection::Automation,
                    theme,
                    cx,
                ))
                .child(nav_item(
                    "more-nav",
                    "cordis-plugin-outline",
                    "More",
                    app.active_section == ActiveSection::Settings,
                    ActiveSection::Settings,
                    theme,
                    cx,
                )),
        )
        // Workspaces Header (Search | Sort/Filter | Add)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_1()
                .mb_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Workspaces"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("ws-search-btn")
                                .size(px(24.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.search_open = !this.search_open;
                                    if !this.search_open {
                                        this.search_query.clear();
                                    }
                                    cx.notify();
                                }))
                                .child(search_icon(theme.text_secondary)),
                        )
                        .child(
                            div()
                                .id("ws-filter-btn")
                                .size(px(24.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(app.ws_filter_menu_open, |d| d.bg(theme.active_item_bg))
                                .when(!app.ws_filter_menu_open, |d| {
                                    d.hover(|s| s.bg(theme.hover_bg))
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let next = !this.ws_filter_menu_open;
                                    this.close_popovers();
                                    this.ws_filter_menu_open = next;
                                    cx.notify();
                                }))
                                .child(sliders_icon(theme.text_secondary)),
                        )
                        .child(
                            div()
                                .id("ws-add-btn")
                                .size(px(24.0))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let idx = this.workspaces.len() + 1;
                                    this.add_workspace(
                                        format!("workspace-{}", idx),
                                        format!("~/github/workspace-{}", idx),
                                    );
                                    cx.notify();
                                }))
                                .child(dsh_icon(
                                    "project-add-outline",
                                    15.0,
                                    theme.text_secondary,
                                )),
                        ),
                ),
        )
        // Optional Search Input
        .when(app.search_open, |s| {
            s.child(
                div()
                    .mb_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(theme.card_bg)
                    .border_1()
                    .border_color(theme.accent_blue)
                    .text_xs()
                    .text_color(if app.search_query.is_empty() {
                        theme.text_muted
                    } else {
                        theme.text_primary
                    })
                    .child(if app.search_query.is_empty() {
                        "Filter sessions... (Esc to close)".to_string()
                    } else {
                        format!("{}|", app.search_query)
                    }),
            )
        })
        // Workspaces & Sessions Tree
        .child(
            div()
                .id("workspaces-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(ws_indices.into_iter().map(|idx| {
                    let ws = &app.workspaces[idx];
                    let ws_id = ws.id;
                    let expanded = ws.expanded
                        || !query_lower.is_empty()
                        || app.ws_group_by == WorkspaceGroupBy::InOneList;

                    let mut filtered: Vec<_> = ws
                        .sessions
                        .iter()
                        .filter(|s| {
                            let arch_ok = match app.ws_archive_filter {
                                ArchiveFilter::HideArchived => !s.archived,
                                ArchiveFilter::All => true,
                                ArchiveFilter::ArchivedOnly => s.archived,
                            };
                            let query_ok = query_lower.is_empty()
                                || s.title.to_lowercase().contains(&query_lower)
                                || ws.name.to_lowercase().contains(&query_lower);
                            arch_ok && query_ok
                        })
                        .collect();

                    // Pinned sessions always sort to top; then by LastUpdated if enabled
                    filtered.sort_by(|a, b| {
                        b.pinned.cmp(&a.pinned).then_with(|| {
                            if app.ws_order_by == WorkspaceOrderBy::LastUpdated {
                                b.updated_at.cmp(&a.updated_at)
                            } else {
                                std::cmp::Ordering::Equal
                            }
                        })
                    });

                    let show_all = app.show_all_sessions.contains(&ws_id) || !query_lower.is_empty();
                    let visible_limit = if show_all { filtered.len() } else { 5 };
                    let hidden_count = filtered.len().saturating_sub(visible_limit);
                    let menu_open = app.ws_context_menu_id == Some(ws_id);

                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .when(app.ws_group_by == WorkspaceGroupBy::Workspace, |d| {
                            d.child(
                                div()
                                    .group("ws-row")
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_1p5()
                                    .py_1()
                                    .rounded_md()
                                    .hover(|s| s.bg(theme.hover_bg))
                                    .child(
                                        div()
                                            .id(gpui::SharedString::from(format!("ws-{}", ws_id)))
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(theme.text_secondary)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_workspace(ws_id);
                                                cx.notify();
                                            }))
                                            .child(dsh_icon(
                                                if expanded {
                                                    "folder-open-outline"
                                                } else {
                                                    "folder-close"
                                                },
                                                15.0,
                                                theme.text_secondary,
                                            ))
                                            .child(ws.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id(gpui::SharedString::from(format!(
                                                        "ws-more-{}",
                                                        ws_id
                                                    )))
                                                    .invisible()
                                                    .group_hover("ws-row", |s| s.visible())
                                                    .px_1()
                                                    .rounded_sm()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .hover(|s| s.text_color(theme.text_primary))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        |_, _, cx| {
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            let next = if this.ws_context_menu_id
                                                                == Some(ws_id)
                                                            {
                                                                None
                                                            } else {
                                                                Some(ws_id)
                                                            };
                                                            this.close_popovers();
                                                            this.ws_context_menu_id = next;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("⋯"),
                                            )
                                            .child(
                                                div()
                                                    .id(gpui::SharedString::from(format!(
                                                        "ws-new-{}",
                                                        ws_id
                                                    )))
                                                    .invisible()
                                                    .group_hover("ws-row", |s| s.visible())
                                                    .px_1()
                                                    .rounded_sm()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.text_muted)
                                                    .hover(|s| s.text_color(theme.text_primary))
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.create_session_in_workspace(ws_id);
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("⊕"),
                                            ),
                                    ),
                            )
                        })
                        // Workspace Context Menu (Rename / Show in Finder / Delete workspace)
                        .when(menu_open, |d| {
                            d.child(
                                deferred(
                                    div()
                                        .absolute()
                                        .left(px(120.0))
                                        .top(px(26.0))
                                        .w(px(164.0))
                                        .p_1()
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
                                                .id(gpui::SharedString::from(format!(
                                                    "ws-finder-{}",
                                                    ws_id
                                                )))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.hover_bg))
                                                .text_xs()
                                                .text_color(theme.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.reveal_workspace_in_finder(ws_id);
                                                    this.ws_context_menu_id = None;
                                                    cx.notify();
                                                }))
                                                .child("📁  Show in Finder"),
                                        )
                                        .child(
                                            div()
                                                .id(gpui::SharedString::from(format!(
                                                    "ws-del-{}",
                                                    ws_id
                                                )))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.hover_bg))
                                                .text_xs()
                                                .text_color(theme.danger_red)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_workspace(ws_id);
                                                    cx.notify();
                                                }))
                                                .child("🗑  Delete workspace"),
                                        ),
                                )
                                .with_priority(20),
                            )
                        })
                        .when(expanded, |parent| {
                            parent
                                .children(filtered.into_iter().take(visible_limit).map(|sess| {
                                    let sess_id = sess.id;
                                    let sess_title = sess.title.clone();
                                    let is_pinned = sess.pinned;
                                    let is_active = sess_id == active_session_id
                                        && app.active_section == ActiveSection::Session;
                                    let is_renaming = app.renaming_session_id == Some(sess_id);

                                    div()
                                        .id(gpui::SharedString::from(format!("sess-{}", sess_id)))
                                        .group("sess-row")
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .pl_5()
                                        .pr_1p5()
                                        .py_1p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .when(is_active, |d| d.bg(theme.active_item_bg))
                                        .when(!is_active, |d| d.hover(|s| s.bg(theme.hover_bg)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_session(ws_id, sess_id);
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_xs()
                                                .font_weight(if is_active {
                                                    gpui::FontWeight::MEDIUM
                                                } else {
                                                    gpui::FontWeight::NORMAL
                                                })
                                                .text_color(theme.text_primary)
                                                .child(if is_renaming {
                                                    format!("{}|", app.rename_buffer)
                                                } else if is_pinned {
                                                    format!("📌 {}", sess.title)
                                                } else {
                                                    sess.title.clone()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .ml_1p5()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.text_muted)
                                                        .child(sess.relative_time.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .id(gpui::SharedString::from(format!(
                                                            "ren-sess-{}",
                                                            sess_id
                                                        )))
                                                        .invisible()
                                                        .group_hover("sess-row", |s| s.visible())
                                                        .size(px(20.0))
                                                        .rounded_sm()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| s.bg(theme.hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.start_rename_session(
                                                                    sess_id,
                                                                    sess_title.clone(),
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(dsh_icon(
                                                            "ellipsis-outline",
                                                            13.0,
                                                            theme.text_secondary,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .id(gpui::SharedString::from(format!(
                                                            "del-sess-{}",
                                                            sess_id
                                                        )))
                                                        .invisible()
                                                        .group_hover("sess-row", |s| s.visible())
                                                        .size(px(20.0))
                                                        .rounded_sm()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| s.bg(theme.hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.archive_or_delete_session(
                                                                    ws_id, sess_id,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(dsh_icon(
                                                            "trash-outline",
                                                            13.0,
                                                            theme.text_secondary,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .id(gpui::SharedString::from(format!(
                                                            "pin-sess-{}",
                                                            sess_id
                                                        )))
                                                        .invisible()
                                                        .group_hover("sess-row", |s| s.visible())
                                                        .size(px(20.0))
                                                        .rounded_sm()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| s.bg(theme.hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.toggle_pin_session(
                                                                    ws_id, sess_id,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(dsh_icon(
                                                            if is_pinned {
                                                                "pin-fill"
                                                            } else {
                                                                "pin-outline"
                                                            },
                                                            13.0,
                                                            if is_pinned {
                                                                theme.accent_blue
                                                            } else {
                                                                theme.text_secondary
                                                            },
                                                        )),
                                                ),
                                        )
                                }))
                                .when(hidden_count > 0, |p| {
                                    p.child(
                                        div()
                                            .id(gpui::SharedString::from(format!(
                                                "more-sess-{}",
                                                ws_id
                                            )))
                                            .pl_5()
                                            .py_1()
                                            .text_xs()
                                            .text_color(theme.text_muted)
                                            .cursor_pointer()
                                            .hover(|s| s.text_color(theme.text_primary))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.show_all_sessions.insert(ws_id);
                                                cx.notify();
                                            }))
                                            .child(format!("Show {} more sessions", hidden_count)),
                                    )
                                })
                        })
                })),
        )
        // Bottom User Footer (click opens Settings / Feedback / Sign out menu)
        .child(
            div()
                .id("user-profile-btn")
                .pt_2()
                .mt_2()
                .border_t_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .gap_2()
                .px_1p5()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = !this.user_menu_open;
                    this.close_popovers();
                    this.user_menu_open = next;
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(24.0))
                        .rounded_full()
                        .bg(theme.badge_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(gpui::white())
                        .child("L"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child("lipi"),
                ),
        )
        // Deferred Workspaces Sort/Filter Popover (Screenshot 10)
        .when(app.ws_filter_menu_open, |sb| {
            sb.child(
                deferred(
                    div()
                        .absolute()
                        .left(px(12.0))
                        .top(px(240.0))
                        .w(px(236.0))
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
                        .child(menu_heading("Group by", theme))
                        .child(filter_opt(
                            "grp-ws",
                            "📁  WorkSpace",
                            app.ws_group_by == WorkspaceGroupBy::Workspace,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_group_by = WorkspaceGroupBy::Workspace;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(filter_opt(
                            "grp-flat",
                            "☰  In one list",
                            app.ws_group_by == WorkspaceGroupBy::InOneList,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_group_by = WorkspaceGroupBy::InOneList;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(div().my_1().h(px(1.0)).bg(theme.border_subtle))
                        .child(menu_heading("Order by", theme))
                        .child(filter_opt(
                            "ord-man",
                            "↕  Manual",
                            app.ws_order_by == WorkspaceOrderBy::Manual,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_order_by = WorkspaceOrderBy::Manual;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(filter_opt(
                            "ord-upd",
                            "◷  Last updated",
                            app.ws_order_by == WorkspaceOrderBy::LastUpdated,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_order_by = WorkspaceOrderBy::LastUpdated;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(div().my_1().h(px(1.0)).bg(theme.border_subtle))
                        .child(menu_heading("Filter sessions", theme))
                        .child(filter_opt(
                            "flt-hide",
                            "Hide archived",
                            app.ws_archive_filter == ArchiveFilter::HideArchived,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_archive_filter = ArchiveFilter::HideArchived;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(filter_opt(
                            "flt-all",
                            "All conversations",
                            app.ws_archive_filter == ArchiveFilter::All,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_archive_filter = ArchiveFilter::All;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        ))
                        .child(filter_opt(
                            "flt-arch",
                            "Archived only",
                            app.ws_archive_filter == ArchiveFilter::ArchivedOnly,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.ws_archive_filter = ArchiveFilter::ArchivedOnly;
                                this.ws_filter_menu_open = false;
                                cx.notify();
                            }),
                        )),
                )
                .with_priority(30),
            )
        })
        // Deferred User Menu Popover (Screenshot 2: Settings ⌘, / Feedback / Sign out)
        .when(app.user_menu_open, |sb| {
            sb.child(
                deferred(
                    div()
                        .absolute()
                        .left(px(12.0))
                        .bottom(px(52.0))
                        .w(px(210.0))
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
                                        .id("user-menu-settings")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.user_menu_open = false;
                                            this.settings_tab = SettingsTab::General;
                                            this.settings_open = true;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(dsh_icon(
                                                    "settings-outline",
                                                    14.0,
                                                    theme.text_secondary,
                                                ))
                                                .child("Settings"),
                                        )
                                        .child(div().text_color(theme.text_muted).child("⌘,")),
                                )
                                .child(
                                    div()
                                        .id("user-menu-feedback")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.user_menu_open = false;
                                            cx.notify();
                                        }))
                                        .child(dsh_icon(
                                            "paper-plane-outline",
                                            14.0,
                                            theme.text_secondary,
                                        ))
                                        .child("Feedback"),
                                )
                                .child(
                                    div()
                                        .id("user-menu-signout")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.user_menu_open = false;
                                            cx.notify();
                                        }))
                                        .child(dsh_icon(
                                            "right-up-outline",
                                            14.0,
                                            theme.text_secondary,
                                        ))
                                        .child("Sign out"),
                                ),
                )
                .with_priority(30),
            )
        })
}

fn menu_heading(label: &'static str, theme: &HarnessTheme) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .text_xs()
        .text_color(theme.text_muted)
        .child(label)
}

fn filter_opt(
    id: &'static str,
    label: &'static str,
    checked: bool,
    theme: &HarnessTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1p5()
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover_bg))
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .text_color(theme.text_primary)
        .on_click(on_click)
        .child(label)
        .when(checked, |d| {
            d.child(div().text_color(theme.accent_blue).child("✓"))
        })
}

fn nav_item(
    id: &'static str,
    icon_name: &'static str,
    label: &'static str,
    active: bool,
    target: ActiveSection,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_1p5()
        .rounded_md()
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .when(active, |d| d.bg(theme.active_item_bg))
        .when(!active, |d| d.hover(|s| s.bg(theme.hover_bg)))
        .text_xs()
        .font_weight(if active {
            gpui::FontWeight::MEDIUM
        } else {
            gpui::FontWeight::NORMAL
        })
        .text_color(theme.text_primary)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.active_section = target;
            cx.notify();
        }))
        .child(dsh_icon(icon_name, 15.0, theme.text_secondary))
        .child(label)
}
