//! GPUI views. Views translate user gestures into use-case / aggregate calls and
//! render state; they hold no business rules of their own.
mod app_view;
mod project_editor;
mod prompts;
mod sidebar;
mod widgets;

pub use app_view::AppView;

/// Key bindings owned by the views (context-scoped, e.g. project list navigation).
pub fn bind_keys(cx: &mut gpui::App) {
    app_view::bind_keys(cx);
    project_editor::bind_keys(cx);
}
