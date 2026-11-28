use gpui::{Rgba, rgb, rgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceMode {
    Light,
    Dark,
    System,
}

/// Exact color tokens extracted from DeepSeek Harness `design-platform.css`.
#[derive(Clone)]
pub struct HarnessTheme {
    pub sidebar_bg: Rgba,
    pub main_bg: Rgba,
    pub card_bg: Rgba,
    pub hover_bg: Rgba,
    pub active_item_bg: Rgba,
    pub border_subtle: Rgba,
    pub border_strong: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent_blue: Rgba,
    pub accent_blue_soft: Rgba,
    pub badge_bg: Rgba,
    pub table_header_bg: Rgba,
    pub code_bg: Rgba,
    pub success_green: Rgba,
    pub danger_red: Rgba,
    pub backdrop: Rgba,
    pub tool_bg: Rgba,
    pub tool_fg: Rgba,
    pub assistant_bg: Rgba,
    pub assistant_fg: Rgba,
    pub user_bg: Rgba,
    pub user_fg: Rgba,
}

impl Default for HarnessTheme {
    fn default() -> Self {
        Self::light()
    }
}

impl HarnessTheme {
    pub fn light() -> Self {
        Self {
            // --dsw-static-neutral-bluish-60 / 55 / 00 / 90 / 150
            sidebar_bg: rgb(0xf5f6f7),
            main_bg: rgb(0xffffff),
            card_bg: rgb(0xffffff),
            hover_bg: rgb(0xedf0f4),
            active_item_bg: rgb(0xe9ecf2),
            border_subtle: rgb(0xe1e5ee),
            border_strong: rgb(0xcfd3d6),
            // --dsw-static-neutral-bluish-1000 / 700 / 500
            text_primary: rgb(0x0f1115),
            text_secondary: rgb(0x61666b),
            text_muted: rgb(0x979da6),
            // --dsw-static-deepseek-500 / 300
            accent_blue: rgb(0x4176e6),
            accent_blue_soft: rgb(0xb7c8fe),
            badge_bg: rgb(0x0f1115),
            table_header_bg: rgb(0xf9fafb),
            code_bg: rgb(0xf5f7fa),
            success_green: rgb(0x22c55e),
            danger_red: rgb(0xef4444),
            backdrop: rgba(0x00000044),
            // --dsw-static-amber-100 / 600, violet, blue-100 / 600
            tool_bg: rgb(0xfef5e7),
            tool_fg: rgb(0xdd8629),
            assistant_bg: rgb(0xf3e8ff),
            assistant_fg: rgb(0x7c3aed),
            user_bg: rgb(0xdbeafe),
            user_fg: rgb(0x2563eb),
        }
    }

    pub fn dark() -> Self {
        Self {
            // --dsw-static-neutral-bluish-950 / 900 / 875 / 850 / 800
            sidebar_bg: rgb(0x1b1b1c),
            main_bg: rgb(0x151517),
            card_bg: rgb(0x232324),
            hover_bg: rgb(0x2c2c2e),
            active_item_bg: rgb(0x353638),
            border_subtle: rgb(0x2c2c2e),
            border_strong: rgb(0x43454a),
            text_primary: rgb(0xf5f6f7),
            text_secondary: rgb(0xadb2b8),
            text_muted: rgb(0x81858c),
            accent_blue: rgb(0x5686fe),
            accent_blue_soft: rgb(0x34415b),
            badge_bg: rgb(0x353638),
            table_header_bg: rgb(0x1b1b1c),
            code_bg: rgb(0x1b1b1c),
            success_green: rgb(0x4ed17e),
            danger_red: rgb(0xf25a5a),
            backdrop: rgba(0x00000088),
            tool_bg: rgb(0x27241f),
            tool_fg: rgb(0xf7ad31),
            assistant_bg: rgb(0x2e1065),
            assistant_fg: rgb(0xa78bfa),
            user_bg: rgb(0x172554),
            user_fg: rgb(0x60a5fa),
        }
    }
}
