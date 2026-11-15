//! Small shared building blocks.
use crate::{assets, state::paths::PathDisplay};
use gpui::{
    div, prelude::*, px, svg, AnyElement, App, Div, ElementId, FontWeight, SharedString, Stateful,
};
use gpui_component::{h_flex, tooltip::Tooltip, v_flex, ActiveTheme};
use std::path::Path;

/// The cuecut lockup: mark plus wordmark, in the current text colour.
/// Proportions follow the brand sheet: wordmark ink is 57% of the mark's
/// diameter, separated by 18%.
pub fn lockup(mark: f32, cx: &App) -> Div {
    let word_h = mark * 0.57;
    let color = cx.theme().foreground;
    h_flex()
        .gap(px(mark * 0.18))
        .items_center()
        .child(
            svg()
                .path(assets::MARK)
                .size(px(mark))
                .flex_none()
                .text_color(color),
        )
        .child(
            svg()
                .path(assets::WORDMARK)
                .w(px(word_h * assets::WORDMARK_ASPECT))
                .h(px(word_h))
                .flex_none()
                .text_color(color),
        )
}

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

/// Tabular (fixed-width) digits, so columns of numbers line up.
pub fn tabular(mut d: Div) -> Div {
    d.text_style()
        .get_or_insert_with(Default::default)
        .font_features = Some(gpui::FontFeatures(std::sync::Arc::new(vec![(
        "tnum".into(),
        1,
    )])));
    d
}

/// Fixed-width table cell. `width = None` means flex to fill. Text that does not
/// fit is cut with an ellipsis.
pub fn cell(content: impl IntoElement, width: Option<f32>) -> Div {
    let c = div().px_1().min_w_0().truncate().child(content);
    match width {
        Some(w) => c.w(px(w)).flex_none(),
        None => c.flex_1().min_w(px(80.)),
    }
}

/// Header row from `(title, width)` pairs.
pub fn header_row(cols: &[(&'static str, Option<f32>)], cx: &App) -> Div {
    header_cells(
        cols.iter().map(|(t, w)| cell(*t, *w).into_any_element()),
        cx,
    )
}

/// Header row from ready-made cells (e.g. right-aligned numeric titles).
pub fn header_cells(cells: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    h_flex()
        .py_1()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().table_head_foreground)
        .bg(cx.theme().table_head)
        .children(cells)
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

/// A file or folder: its name prominent, the parent folder muted and shortened from
/// the start, the full path in a hover tooltip. `None` shows `empty` muted.
pub fn path_label(
    id: impl Into<ElementId>,
    path: Option<&Path>,
    empty: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let row = h_flex().id(id).min_w_0().gap_2().items_baseline().text_sm();
    let Some(path) = path.filter(|p| !p.as_os_str().is_empty()) else {
        return row.child(div().text_color(cx.theme().muted_foreground).child(empty));
    };
    let d = PathDisplay::new(path);
    let full = SharedString::from(d.full);
    row.child(
        div()
            .flex_shrink_0()
            .max_w(gpui::relative(0.6))
            .font_weight(FontWeight::MEDIUM)
            .truncate()
            .child(d.name),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .truncate()
            .child(d.parent),
    )
    .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}
