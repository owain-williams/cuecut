//! GPUI views. Views translate user gestures into use-case / aggregate calls and
//! render state; they hold no business rules of their own.
mod app_view;
mod project_editor;
mod sidebar;
mod widgets;

pub use app_view::AppView;
