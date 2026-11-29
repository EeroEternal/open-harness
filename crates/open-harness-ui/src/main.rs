mod actions;
mod assets;
mod chat_view;
mod composer;
mod features;
mod icons;
mod new_session;
mod overlay;
mod right_panel;
mod sections;
mod settings_modal;
mod sidebar;
mod sidebar_menus;
mod state;
mod theme;
mod trajectory;

use assets::Assets;
use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px,
    size,
};
use state::HarnessApp;

fn main() {
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Open Harness".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(14.0), px(14.0))),
                }),
                ..Default::default()
            },
            |window, cx| {
                let entity = cx.new(HarnessApp::new);
                let focus_handle = entity.read(cx).focus_handle.clone();
                window.focus(&focus_handle);
                entity
            },
        )
        .expect("open main window");
    });
}
