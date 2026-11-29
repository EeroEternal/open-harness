use crate::icons::dsh_icon;
use crate::state::{ActiveSection, AutomationTab, HarnessApp};
use crate::theme::HarnessTheme;
use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*};

pub fn render_section_view(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    if app.active_section == ActiveSection::Automation {
        let filtered_tasks: Vec<_> = app
            .automation_tasks
            .iter()
            .filter(|t| app.automation_tab == AutomationTab::All || t.status == app.automation_tab)
            .cloned()
            .collect();

        return div()
            .id("section-scroll")
            .flex_1()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .gap_5()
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
                            .id("auto-new-top")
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
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.create_automation_task();
                                cx.notify();
                            }))
                            .child(dsh_icon("plus-outline", 13.0, gpui::rgb(0xffffff)))
                            .child("New"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(auto_tab_pill(
                        "auto-t-en",
                        "Enabled",
                        AutomationTab::Enabled,
                        app,
                        theme,
                        cx,
                    ))
                    .child(auto_tab_pill(
                        "auto-t-pa",
                        "Paused",
                        AutomationTab::Paused,
                        app,
                        theme,
                        cx,
                    ))
                    .child(auto_tab_pill(
                        "auto-t-ed",
                        "Ended",
                        AutomationTab::Ended,
                        app,
                        theme,
                        cx,
                    ))
                    .child(auto_tab_pill(
                        "auto-t-al",
                        "All",
                        AutomationTab::All,
                        app,
                        theme,
                        cx,
                    )),
            )
            .when(filtered_tasks.is_empty(), |col| {
                col.child(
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
                                .id("auto-new-empty")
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
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.create_automation_task();
                                    cx.notify();
                                }))
                                .child("New automation task"),
                        ),
                )
            })
            .when(!filtered_tasks.is_empty(), |col| {
                col.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(filtered_tasks.into_iter().map(|task| {
                            let tid = task.id;
                            let is_enabled = task.status == AutomationTab::Enabled;
                            div()
                                .p_3p5()
                                .rounded_xl()
                                .border_1()
                                .border_color(theme.border_subtle)
                                .bg(theme.card_bg)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(theme.text_primary)
                                                .child(task.title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.text_muted)
                                                .child(format!(
                                                    "{} · {}",
                                                    task.schedule, task.prompt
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
                                                .id(gpui::SharedString::from(format!(
                                                    "arun-{}",
                                                    tid
                                                )))
                                                .px_2p5()
                                                .py_1()
                                                .rounded_md()
                                                .bg(theme.accent_blue)
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(gpui::white())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_automation_task(tid, cx);
                                                }))
                                                .child("Run"),
                                        )
                                        .child(
                                            div()
                                                .id(gpui::SharedString::from(format!(
                                                    "atog-{}",
                                                    tid
                                                )))
                                                .px_2p5()
                                                .py_1()
                                                .rounded_md()
                                                .border_1()
                                                .border_color(theme.border_subtle)
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_automation_task(tid);
                                                    cx.notify();
                                                }))
                                                .child(if is_enabled {
                                                    "Pause"
                                                } else {
                                                    "Enable"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id(gpui::SharedString::from(format!(
                                                    "adel-{}",
                                                    tid
                                                )))
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.danger_red)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_automation_task(tid);
                                                    cx.notify();
                                                }))
                                                .child("Delete"),
                                        ),
                                )
                        })),
                )
            })
            .into_any_element();
    }

    let cards: Vec<(&str, String)> = match app.active_section {
        ActiveSection::Plugins => vec![
            (
                "rust-agent-loop",
                format!("Pure-Rust native agent runtime: {}", app.runtime_status),
            ),
            (
                "workspace-tools",
                "Built-in list_dir, read_file, write_file, edit_file, grep_search, run_bash with workspace confinement".into(),
            ),
            (
                "sqlite-fts5",
                "Local SQLite WAL full-text session search & persistent drafts".into(),
            ),
            (
                "gpui-renderer",
                "Zero-Node, zero-Electron GPU-accelerated cross-platform UI".into(),
            ),
        ],
        ActiveSection::Settings => app
            .providers
            .iter()
            .map(|p| {
                let has_key = !p.resolved_api_key().is_empty();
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

fn auto_tab_pill(
    id: &'static str,
    label: &'static str,
    tab: AutomationTab,
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let active = app.automation_tab == tab;
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_lg()
        .cursor_pointer()
        .when(active, |d| {
            d.bg(theme.active_item_bg)
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text_primary)
        })
        .when(!active, |d| {
            d.text_color(theme.text_secondary)
                .hover(|s| s.bg(theme.hover_bg))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.automation_tab = tab;
            cx.notify();
        }))
        .child(label)
}
