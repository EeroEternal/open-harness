use gpui::{IntoElement, Rgba, Styled, px, svg};

/// Renders an official DeepSeek Harness SVG icon embedded from `assets/icons/`.
pub fn dsh_icon(name: &'static str, size_px: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(format!("icons/{}.svg", name))
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}

pub fn sidebar_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("panel-left-outline", 16.0, color)
}

pub fn right_panel_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("panel-left-outline", 16.0, color)
}

pub fn sliders_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("sliders-two-outline", 15.0, color)
}

pub fn search_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("search-outline", 15.0, color)
}

pub fn plus_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("plus-outline", 15.0, color)
}

pub fn dots_icon(color: Rgba) -> impl IntoElement {
    dsh_icon("ellipsis-outline", 16.0, color)
}

pub fn shield_icon(color: Rgba, _inner_glyph: &'static str) -> impl IntoElement {
    dsh_icon("shield-outline", 15.0, color)
}
