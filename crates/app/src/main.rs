//! Riot Asset Slicer desktop app (GPUI). Composition root + UI.
//
// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod assets;
mod services;
mod state;
mod theme;
mod views;

use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};
use gpui_component::Root;
use services::Services;
use views::AppView;

fn main() {
    // `RIOT_ASSET_SLICER_PROJECTS_DIR` overrides where project files live (testing, portable installs).
    let projects_dir = std::env::var_os("RIOT_ASSET_SLICER_PROJECTS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(infra_persistence::default_projects_dir);
    let services = Services::wire(projects_dir);

    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            actions::bind_keys(cx);
            views::bind_keys(cx);
            actions::set_menus(cx);

            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1280.), px(860.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1000.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(actions::APP_NAME.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut app_view = None;
            let window = cx
                .open_window(options, |window, cx| {
                    theme::sync(window, cx);
                    let view = cx.new(|cx| AppView::new(services, window, cx));
                    app_view = Some(view.downgrade());
                    cx.new(|cx| Root::new(view, window, cx))
                })
                .expect("failed to open main window");
            if let Some(view) = app_view {
                actions::register(cx, window, view);
            }
            cx.activate(true);
        });
}
