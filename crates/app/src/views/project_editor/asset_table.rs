//! Ordered asset table: name, target LUFS, move up/down, add, remove.
use super::ProjectEditor;
use crate::views::widgets::{self, cell};
use gpui::{div, prelude::*, Context};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex,
    input::Input,
    v_flex, ActiveTheme, Disableable, Sizable,
};

const COLS: [(&str, Option<f32>); 4] = [
    ("#", Some(32.)),
    ("Asset name", None),
    ("Target LUFS", Some(120.)),
    ("", Some(190.)),
];

impl ProjectEditor {
    pub(super) fn render_asset_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.rows.len();
        let rows = self.rows.iter().enumerate().map(|(i, row)| {
            let id = row.id;
            let errors: Vec<String> = row
                .name_error
                .iter()
                .chain(row.lufs_error.iter())
                .cloned()
                .collect();
            let highlight = (!errors.is_empty()).then(|| cx.theme().danger.opacity(0.08));
            let actions = h_flex()
                .gap_1()
                .child(
                    Button::new(("up", i))
                        .xsmall()
                        .label("▲")
                        .tooltip("Move up")
                        .disabled(i == 0)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.move_asset(id, i - 1, window, cx)
                        })),
                )
                .child(
                    Button::new(("down", i))
                        .xsmall()
                        .label("▼")
                        .tooltip("Move down")
                        .disabled(i + 1 >= count)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.move_asset(id, i + 1, window, cx)
                        })),
                )
                .child(
                    Button::new(("remove", i))
                        .xsmall()
                        .danger()
                        .label("Remove")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.remove_asset(id, window, cx)
                        })),
                );
            v_flex()
                .child(widgets::table_row(
                    i,
                    vec![
                        cell(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{}", i + 1)),
                            COLS[0].1,
                        )
                        .into_any_element(),
                        cell(Input::new(&row.name).small(), COLS[1].1).into_any_element(),
                        cell(Input::new(&row.lufs).small(), COLS[2].1).into_any_element(),
                        cell(actions, COLS[3].1).into_any_element(),
                    ],
                    highlight,
                    cx,
                ))
                .children(
                    errors
                        .into_iter()
                        .map(|e| div().pl_10().child(widgets::error_text(e, cx))),
                )
        });

        widgets::section("Assets (in marker order)", cx)
            .child(widgets::muted(
                "Asset 1 takes the first in/out marker pair, asset 2 the second, and so on.",
                cx,
            ))
            .child(
                v_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(widgets::header_row(&COLS, cx))
                    .children(rows)
                    .when(count == 0, |d| {
                        d.child(div().p_2().child(widgets::muted("No assets yet.", cx)))
                    }),
            )
            .children(self.table_error.clone().map(|e| widgets::error_text(e, cx)))
            .child(
                h_flex().child(
                    Button::new("add-asset")
                        .small()
                        .label("+ Add asset")
                        .on_click(cx.listener(|this, _, window, cx| this.add_asset(window, cx))),
                ),
            )
    }
}
