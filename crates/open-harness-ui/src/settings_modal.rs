use crate::icons::dsh_icon;
use crate::overlay::{ActiveOverlay, DialogSize, InputFocus};
use crate::state::HarnessApp;
use crate::theme::{AppearanceMode, HarnessTheme};
use gpui::{Context, IntoElement, MouseButton, ParentElement, Styled, div, prelude::*, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Account,
    General,
    Models,
    BuiltInPlugins,
    AgentPresets,
}

pub fn render_settings_modal(
    app: &HarnessApp,
    active_tab: SettingsTab,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let (modal_w, modal_h) = DialogSize::Large.dimensions();
    div()
        .id("settings-backdrop")
        .absolute()
        .inset_0()
        .bg(theme.backdrop)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.close_settings();
                cx.notify();
            }),
        )
        .child(
            div()
                .id("settings-dialog")
                .w(modal_w)
                .h(modal_h)
                .rounded_2xl()
                .bg(theme.card_bg)
                .border_1()
                .border_color(theme.border_subtle)
                .shadow_2xl()
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                // Modal Header
                .child(
                    div()
                        .h(px(54.0))
                        .px_6()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child("Settings"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .id("open-cfg-btn")
                                        .px_3()
                                        .py_1()
                                        .rounded_lg()
                                        .border_1()
                                        .border_color(theme.border_subtle)
                                        .text_xs()
                                        .text_color(theme.text_primary)
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_config_file();
                                            cx.notify();
                                        }))
                                        .child("Open configuration file"),
                                )
                                .child(
                                    div()
                                        .id("close-settings-btn")
                                        .size(px(26.0))
                                        .rounded_md()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover_bg))
                                        .text_sm()
                                        .text_color(theme.text_secondary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_settings();
                                            cx.notify();
                                        }))
                                        .child(dsh_icon(
                                            "close-outline",
                                            14.0,
                                            theme.text_secondary,
                                        )),
                                ),
                        ),
                )
                // Modal Body: Left Nav + Right Content
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .px_4()
                        .pb_5()
                        .gap_6()
                        // Left Navigation
                        .child(
                            div()
                                .w(px(176.0))
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(settings_nav_item(
                                    "set-tab-account",
                                    "user-outline",
                                    "Account",
                                    active_tab == SettingsTab::Account,
                                    SettingsTab::Account,
                                    theme,
                                    cx,
                                ))
                                .child(settings_nav_item(
                                    "set-tab-general",
                                    "settings-outline",
                                    "General",
                                    active_tab == SettingsTab::General,
                                    SettingsTab::General,
                                    theme,
                                    cx,
                                ))
                                .child(settings_nav_item(
                                    "set-tab-models",
                                    "database-outline",
                                    "Models",
                                    active_tab == SettingsTab::Models,
                                    SettingsTab::Models,
                                    theme,
                                    cx,
                                ))
                                .child(settings_nav_item(
                                    "set-tab-plugins",
                                    "sliders-two-outline",
                                    "Built-in plugins",
                                    active_tab == SettingsTab::BuiltInPlugins,
                                    SettingsTab::BuiltInPlugins,
                                    theme,
                                    cx,
                                ))
                                .child(settings_nav_item(
                                    "set-tab-presets",
                                    "agent-preset-outline",
                                    "Agent presets",
                                    active_tab == SettingsTab::AgentPresets,
                                    SettingsTab::AgentPresets,
                                    theme,
                                    cx,
                                )),
                        )
                        // Right Content Area
                        .child(
                            div()
                                .id("settings-content-scroll")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .pr_2()
                                .child(match active_tab {
                                    SettingsTab::Account => render_account_tab(theme).into_any_element(),
                                    SettingsTab::General => {
                                        render_general_tab(app, theme, cx).into_any_element()
                                    }
                                    SettingsTab::Models => {
                                        render_models_tab(app, theme, cx).into_any_element()
                                    }
                                    SettingsTab::BuiltInPlugins => {
                                        render_plugins_tab(app, theme).into_any_element()
                                    }
                                    SettingsTab::AgentPresets => {
                                        render_presets_tab(theme).into_any_element()
                                    }
                                }),
                        ),
                ),
        )
}

fn settings_nav_item(
    id: &'static str,
    icon_name: &'static str,
    label: &'static str,
    active: bool,
    tab: SettingsTab,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded_lg()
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
            this.overlay = ActiveOverlay::Settings(tab);
            cx.notify();
        }))
        .child(dsh_icon(icon_name, 15.0, theme.text_secondary))
        .child(label)
}

fn render_account_tab(theme: &HarnessTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .p_4()
                .rounded_xl()
                .border_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(38.0))
                                .rounded_full()
                                .bg(theme.badge_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .text_color(gpui::white())
                                .child("L"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text_primary)
                                        .child("lipi"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child("Open Harness Local Account"),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_secondary)
                        .child("More account information ↗"),
                ),
        )
        .child(
            div()
                .p_4()
                .rounded_xl()
                .border_1()
                .border_color(theme.border_subtle)
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_secondary)
                                .child("Configured Providers"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .child("5 Active"),
                        ),
                )
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().text_color(theme.text_muted).child("Runtime"))
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .bg(theme.badge_bg)
                                .text_xs()
                                .text_color(gpui::white())
                                .child("View usage"),
                        ),
                ),
        )
}

fn render_general_tab(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    let perm_label = format!("{} ⌄", app.settings.default_permission.label());
    let lang_label = format!("{} ⌄", app.settings.language);
    let font_label = format!("{} px ⌄", app.settings.font_size_px);
    let work_label = format!("{} ⌄", app.settings.work_details);
    let collapse_label = format!("{} ⌄", app.settings.collapse_work_details);

    div()
        .flex()
        .flex_col()
        .gap_5()
        .child(setting_row(
            "set-perm",
            "Permission",
            "Choose the default permission mode for new sessions",
            perm_label,
            theme,
            cx.listener(|this, _, _, cx| {
                this.cycle_default_permission();
                cx.notify();
            }),
        ))
        .child(setting_row(
            "set-lang",
            "Language",
            "",
            lang_label,
            theme,
            cx.listener(|this, _, _, cx| {
                this.cycle_language();
                cx.notify();
            }),
        ))
        // Appearance 3-card selector (Light / Dark / System)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child("Appearance"),
                )
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(appearance_card(
                            "app-light",
                            "light-outline",
                            "Light",
                            app.appearance == AppearanceMode::Light,
                            AppearanceMode::Light,
                            theme,
                            cx,
                        ))
                        .child(appearance_card(
                            "app-dark",
                            "dark-outline",
                            "Dark",
                            app.appearance == AppearanceMode::Dark,
                            AppearanceMode::Dark,
                            theme,
                            cx,
                        ))
                        .child(appearance_card(
                            "app-sys",
                            "followsystem-outline",
                            "System",
                            app.appearance == AppearanceMode::System,
                            AppearanceMode::System,
                            theme,
                            cx,
                        )),
                ),
        )
        .child(setting_row(
            "set-font",
            "Font size",
            "Only affects conversation content",
            font_label,
            theme,
            cx.listener(|this, _, _, cx| {
                this.cycle_font_size();
                cx.notify();
            }),
        ))
        .child(setting_row(
            "set-work",
            "Work details",
            "Choose how much detail to show for tool calls",
            work_label,
            theme,
            cx.listener(|this, _, _, cx| {
                this.cycle_work_details();
                cx.notify();
            }),
        ))
        .child(setting_row(
            "set-collapse",
            "When to Collapse Work Details",
            "Choose when to automatically collapse work details",
            collapse_label,
            theme,
            cx.listener(|this, _, _, cx| {
                this.cycle_collapse_work_details();
                cx.notify();
            }),
        ))
}

fn appearance_card(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    mode: AppearanceMode,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .py_4()
        .rounded_xl()
        .border_1()
        .border_color(if active {
            theme.accent_blue
        } else {
            theme.border_subtle
        })
        .bg(if active {
            theme.table_header_bg
        } else {
            theme.card_bg
        })
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover_bg))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_appearance(mode);
            cx.notify();
        }))
        .child(dsh_icon(icon, 18.0, theme.text_primary))
        .child(div().text_xs().text_color(theme.text_primary).child(label))
}

fn setting_row(
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    value: String,
    theme: &HarnessTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .pb_3()
        .border_b_1()
        .border_color(theme.border_subtle)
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
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .child(title),
                )
                .when(!subtitle.is_empty(), |d| {
                    d.child(div().text_xs().text_color(theme.text_muted).child(subtitle))
                }),
        )
        .child(
            div()
                .id(id)
                .px_3()
                .py_1p5()
                .rounded_lg()
                .bg(theme.sidebar_bg)
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg))
                .text_xs()
                .text_color(theme.text_primary)
                .on_click(on_click)
                .child(value),
        )
}

fn render_models_tab(
    app: &HarnessApp,
    theme: &HarnessTheme,
    cx: &mut Context<HarnessApp>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child("Models"),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.text_muted)
                .child("Enter your API keys to use models from the following providers."),
        )
        .children(app.providers.iter().map(|p| {
            let has_key = !p.resolved_api_key().is_empty();
            let pid = p.id.clone();
            let pid_click = pid.clone();
            let is_editing = matches!(
                &app.input_focus,
                InputFocus::EditProviderKey(id) if id == &pid
            );
            let masked = if app.provider_key_buffer.len() > 10 {
                format!(
                    "{}...{}|",
                    &app.provider_key_buffer[..6],
                    &app.provider_key_buffer[app.provider_key_buffer.len() - 4..]
                )
            } else if app.provider_key_buffer.is_empty() {
                "Paste API key (Cmd+V) and press Enter".to_string()
            } else {
                format!("{}|", app.provider_key_buffer)
            };

            div()
                .p_3()
                .rounded_xl()
                .border_1()
                .border_color(if is_editing {
                    theme.accent_blue
                } else {
                    theme.border_subtle
                })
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
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text_primary)
                                        .child(p.kind.display_name()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(if has_key {
                                            theme.success_green
                                        } else {
                                            theme.text_muted
                                        })
                                        .child(if has_key { "● Connected" } else { "● Not set" }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_muted)
                                        .child(p.api_key_env.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!("edit-prov-{}", pid)))
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .border_1()
                                .border_color(theme.border_subtle)
                                .text_xs()
                                .text_color(theme.text_primary)
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.hover_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_edit_provider(pid_click.clone());
                                    cx.notify();
                                }))
                                .child("Edit"),
                        ),
                )
                .when(is_editing, |card| {
                    card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(theme.sidebar_bg)
                                    .border_1()
                                    .border_color(theme.accent_blue)
                                    .text_xs()
                                    .text_color(theme.text_primary)
                                    .child(masked),
                            )
                            .child(
                                div()
                                    .id("save-prov-btn")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(theme.accent_blue)
                                    .text_xs()
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_editing_provider();
                                        cx.notify();
                                    }))
                                    .child("Save"),
                            ),
                    )
                })
        }))
        .child(
            div()
                .id("add-provider-btn")
                .py_3()
                .rounded_xl()
                .border_1()
                .border_dashed()
                .border_color(theme.border_strong)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg))
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text_primary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.add_custom_provider();
                    cx.notify();
                }))
                .child("+ Add model provider"),
        )
}

fn render_plugins_tab(app: &HarnessApp, theme: &HarnessTheme) -> impl IntoElement {
    let items = [
        ("rust-agent-loop", format!("Status: {}", app.runtime_status)),
        ("workspace-tools", "Pure-Rust list_dir, read_file, write_file, edit_file, grep_search, run_bash".into()),
        ("sqlite-fts5", "Local full-text search & crash-safe draft persistence".into()),
        ("gpui-renderer", "Native Metal / Vulkan / DirectX GPU desktop UI".into()),
    ];
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(items.into_iter().map(|(name, desc)| {
            div()
                .p_3()
                .rounded_xl()
                .border_1()
                .border_color(theme.border_subtle)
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
                                .child(name),
                        )
                        .child(div().text_xs().text_color(theme.text_muted).child(desc)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.success_green)
                        .child("Enabled"),
                )
        }))
}

fn render_presets_tab(theme: &HarnessTheme) -> impl IntoElement {
    let presets = [
        ("Standard", "Balanced coding agent with workspace tools & approval prompts"),
        ("Researcher", "Read-only exploration with fast parallel file & grep tools"),
        ("Autonomous", "Full-access agent loop for trusted sandboxes"),
    ];
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(presets.into_iter().map(|(name, desc)| {
            div()
                .p_3()
                .rounded_xl()
                .border_1()
                .border_color(theme.border_subtle)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(name),
                )
                .child(div().text_xs().text_color(theme.text_muted).child(desc))
        }))
}
