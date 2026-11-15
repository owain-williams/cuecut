//! Riot Asset Slicer desktop app (GPUI). Composition root + UI.
//
// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod services;
mod state;
mod views;

use gpui::{
    actions, px, size, App, AppContext, Application, Bounds, KeyBinding, TitlebarOptions,
    WindowBounds, WindowOptions,
};
use gpui_component::Root;
use services::Services;
use views::AppView;

actions!(riot_asset_slicer, [Quit]);

fn main() {
    // `RIOT_ASSET_SLICER_PROJECTS_DIR` overrides where project files live (testing, portable installs).
    let projects_dir = std::env::var_os("RIOT_ASSET_SLICER_PROJECTS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(infra_persistence::default_projects_dir);
    let services = Services::wire(projects_dir);

    Application::new().run(move |cx: &mut App| {
        gpui_component::init(cx);

        cx.on_action(|_: &Quit, cx| cx.quit());
        #[cfg(target_os = "macos")]
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        #[cfg(not(target_os = "macos"))]
        cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1280.), px(860.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Riot Asset Slicer".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| AppView::new(services, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("failed to open main window");
        cx.activate(true);
    });
}
