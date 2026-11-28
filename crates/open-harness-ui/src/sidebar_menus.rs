use crate::icons::dsh_icon;
use crate::settings_modal::SettingsTab;
use crate::state::{ArchiveFilter, HarnessApp, WorkspaceGroupBy, WorkspaceOrderBy};
use crate::theme::HarnessTheme;
use gpui::{
    Context, IntoElement, MouseButton, ParentElement, Styled, deferred, div, prelude::*, px,
};

pub fn render_ws_filter_popover(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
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
                "WorkSpace",
                app.ws_group_by == WorkspaceGroupBy::Workspace,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.ws_group_by = WorkspaceGroupBy::Workspace;
                    this.overlay.close();
                    cx.notify();
                }),
            ))
            .child(filter_opt(
                "grp-flat",
                "In one list",
                app.ws_group_by == WorkspaceGroupBy::InOneList,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.ws_group_by = WorkspaceGroupBy::InOneList;
                    this.overlay.close();
                    cx.notify();
                }),
            ))
            .child(div().my_1().h(px(1.0)).bg(theme.border_subtle))
            .child(menu_heading("Order by", theme))
            .child(filter_opt(
                "ord-man",
                "Manual",
                app.ws_order_by == WorkspaceOrderBy::Manual,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.ws_order_by = WorkspaceOrderBy::Manual;
                    this.overlay.close();
                    cx.notify();
                }),
            ))
            .child(filter_opt(
                "ord-upd",
                "Last updated",
                app.ws_order_by == WorkspaceOrderBy::LastUpdated,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.ws_order_by = WorkspaceOrderBy::LastUpdated;
                    this.overlay.close();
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
                    this.overlay.close();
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
                    this.overlay.close();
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
                    this.overlay.close();
                    cx.notify();
                }),
            )),
    )
    .with_priority(30)
}

pub fn render_user_menu_popover(
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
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
                        this.open_settings(SettingsTab::General);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(dsh_icon("settings-outline", 14.0, theme.text_secondary))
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
                        this.overlay.close();
                        cx.notify();
                    }))
                    .child(dsh_icon("paper-plane-outline", 14.0, theme.text_secondary))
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
                        this.overlay.close();
                        cx.notify();
                    }))
                    .child(dsh_icon("right-up-outline", 14.0, theme.text_secondary))
                    .child("Sign out"),
            ),
    )
    .with_priority(30)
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
            d.child(dsh_icon("check-outline", 13.0, theme.accent_blue))
        })
}
