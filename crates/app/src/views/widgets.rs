//! Small shared building blocks.
use gpui::{div, prelude::*, px, AnyElement, App, Div, FontWeight, SharedString};
use gpui_component::{h_flex, v_flex, ActiveTheme};

/// Titled card-like section.
pub fn section(title: impl Into<SharedString>, cx: &App) -> Div {
    v_flex()
        .gap_2()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
}

/// Label above a control, with an optional inline validation error below it.
pub fn field(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    error: Option<&String>,
    cx: &App,
) -> Div {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(control)
        .children(error.map(|e| error_text(e.clone(), cx)))
}

pub fn error_text(msg: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().danger)
        .child(msg.into())
}

pub fn muted(msg: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(msg.into())
}

/// Fixed-width table cell. `width = None` means flex to fill.
pub fn cell(content: impl IntoElement, width: Option<f32>) -> Div {
    let c = div().px_1().overflow_hidden().child(content);
    match width {
        Some(w) => c.w(px(w)).flex_none(),
        None => c.flex_1().min_w(px(80.)),
    }
}

/// Header row from `(title, width)` pairs.
pub fn header_row(cols: &[(&'static str, Option<f32>)], cx: &App) -> Div {
    h_flex()
        .py_1()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().table_head_foreground)
        .bg(cx.theme().table_head)
        .children(cols.iter().map(|(t, w)| cell(*t, *w).into_any_element()))
}

/// Data row with zebra striping and an optional highlight colour.
pub fn table_row(
    index: usize,
    cells: Vec<AnyElement>,
    highlight: Option<gpui::Hsla>,
    cx: &App,
) -> Div {
    let bg = highlight.unwrap_or(if index % 2 == 1 {
        cx.theme().table_even
    } else {
        cx.theme().table
    });
    h_flex()
        .py_1()
        .text_sm()
        .items_center()
        .bg(bg)
        .border_b_1()
        .border_color(cx.theme().table_row_border)
        .children(cells)
}
