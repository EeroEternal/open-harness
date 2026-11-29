use crate::settings_modal::SettingsTab;
use gpui::{Pixels, px};
use uuid::Uuid;

/// Unified dialog size presets (adopted from opencode-rune's `DialogSize` discipline).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum DialogSize {
    Normal,
    Large,
    XLarge,
}

impl DialogSize {
    pub fn dimensions(self) -> (Pixels, Pixels) {
        match self {
            Self::Normal => (px(480.0), px(368.0)),
            Self::Large => (px(760.0), px(560.0)),
            Self::XLarge => (px(880.0), px(680.0)),
        }
    }
}

/// Mutually exclusive active overlay / popover / modal layer.
/// Eliminates combinations of independent `*_open: bool` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveOverlay {
    #[default]
    None,
    AttachMenu,
    ModelMenu,
    ModeMenu,
    SessionMenu,
    UserMenu,
    WorkspaceFilter,
    WorkspaceContext(Uuid),
    NewSessionWorkspaceMenu,
    SessionModeMenu,
    Settings(SettingsTab),
}

impl ActiveOverlay {
    pub fn is_open(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn is_settings(self) -> bool {
        matches!(self, Self::Settings(_))
    }

    pub fn settings_tab(self) -> Option<SettingsTab> {
        match self {
            Self::Settings(tab) => Some(tab),
            _ => None,
        }
    }

    /// Toggles `target`: closes if already active, otherwise replaces any open overlay.
    pub fn toggle(&mut self, target: Self) {
        if *self == target {
            *self = Self::None;
        } else {
            *self = target;
        }
    }

    pub fn close(&mut self) {
        *self = Self::None;
    }
}

/// Mutually exclusive keyboard input target.
/// Guarantees keystrokes always route to exactly one active editor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum InputFocus {
    #[default]
    Composer,
    Search,
    TrajectorySearch,
    TerminalInput,
    RenameSession(Uuid),
    EditProviderKey(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_toggle_is_mutually_exclusive() {
        let mut ov = ActiveOverlay::None;
        ov.toggle(ActiveOverlay::ModelMenu);
        assert_eq!(ov, ActiveOverlay::ModelMenu);

        // Opening ModeMenu automatically closes ModelMenu
        ov.toggle(ActiveOverlay::ModeMenu);
        assert_eq!(ov, ActiveOverlay::ModeMenu);

        // Toggling ModeMenu again closes it
        ov.toggle(ActiveOverlay::ModeMenu);
        assert_eq!(ov, ActiveOverlay::None);
    }

    #[test]
    fn settings_overlay_preserves_tab() {
        let mut ov = ActiveOverlay::None;
        ov.toggle(ActiveOverlay::Settings(SettingsTab::Models));
        assert!(ov.is_settings());
        assert_eq!(ov.settings_tab(), Some(SettingsTab::Models));
        ov.close();
        assert!(!ov.is_open());
    }
}
