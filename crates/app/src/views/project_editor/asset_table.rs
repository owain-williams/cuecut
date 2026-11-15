//! Ordered asset table: drag handle, name, target LUFS, add, remove.
//!
//! Rows reorder by dragging the grip on the left. While a row is being dragged, a line
//! shows where it will land. With focus in a row's field, ⌥↑ / ⌥↓ (Alt on other
//! platforms) move that row from the keyboard.
use super::{AddAsset, ProjectEditor};
use crate::{
    assets,
    views::widgets::{self, cell},
};
use domain::AssetId;
use gpui::{div, prelude::*, px, App, Context, Hsla, SharedString, Window};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex,
    input::Input,
    tooltip::Tooltip,
    v_flex, ActiveTheme, Icon, IconName, Sizable,
};

gpui::actions!(asset_table, [MoveAssetUp, MoveAssetDown]);

/// Key context of one asset row, so the move shortcuts act on the focused row.
const ROW_CONTEXT: &str = "AssetRow";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("alt-up", MoveAssetUp, Some(ROW_CONTEXT)),
        gpui::KeyBinding::new("alt-down", MoveAssetDown, Some(ROW_CONTEXT)),
    ]);
}

#[cfg(target_os = "macos")]
const HANDLE_TOOLTIP: &str = "Drag to reorder · ⌥↑ ⌥↓ from a field";
#[cfg(not(target_os = "macos"))]
const HANDLE_TOOLTIP: &str = "Drag to reorder · Alt+↑ Alt+↓ from a field";

const COLS: [(&str, Option<f32>); 5] = [
    ("", Some(28.)),
    ("#", Some(28.)),
    ("Asset name", None),
    ("Target LUFS", Some(120.)),
    ("", Some(84.)),
];

/// What travels with a row drag.
#[derive(Clone)]
struct DraggedAsset {
    id: AssetId,
    from: usize,
    index_label: SharedString,
    name: SharedString,
}

/// The card that follows the cursor while a row is dragged.
struct DragPreview(DraggedAsset);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        h_flex()
            .gap_2()
            .pl_1()
            .pr_3()
            .py_1()
            .min_w(px(180.))
            .rounded_md()
            .bg(t.popover)
            .text_color(t.popover_foreground)
            .border_1()
            .border_color(t.primary)
            .shadow_lg()
            .text_sm()
            .child(div().p_1().child(grip_dots(t.primary)))
            .child(
                widgets::tabular(div())
                    .text_color(t.muted_foreground)
                    .child(self.0.index_label.clone()),
            )
            .child(self.0.name.clone())
    }
}

/// Two columns of three dots: the conventional "grab here to move" mark.
fn grip_dots(color: Hsla) -> impl IntoElement {
    let dot = move || div().size(px(3.)).rounded_full().bg(color);
    let column = move || v_flex().gap(px(3.)).children((0..3).map(|_| dot()));
    h_flex().gap(px(3.)).child(column()).child(column())
}

/// Index after removing the row at `from` and inserting it at `slot`, or `None`
/// when the row would land where it already is.
fn target_index(from: usize, slot: usize) -> Option<usize> {
    let to = if slot > from { slot - 1 } else { slot };
    (to != from).then_some(to)
}

impl ProjectEditor {
    fn drop_asset(&mut self, dragged: &DraggedAsset, window: &mut Window, cx: &mut Context<Self>) {
        let slot = self.reorder.take().map(|(_, slot)| slot);
        match slot.and_then(|slot| target_index(dragged.from, slot)) {
            Some(to) => self.move_asset(dragged.id, to, window, cx),
            None => cx.notify(),
        }
    }

    fn nudge_asset(&mut self, id: AssetId, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.rows.iter().position(|r| r.id == id) else {
            return;
        };
        let to = if up { i.checked_sub(1) } else { Some(i + 1) };
        if let Some(to) = to.filter(|&to| to < self.rows.len()) {
            self.move_asset(id, to, window, cx);
        }
    }

    pub(super) fn render_asset_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.rows.len();
        // A drag that ended outside the table never reaches `on_drop`; ignore its state.
        let reorder = self.reorder.filter(|_| cx.has_active_drag());
        let primary = cx.theme().primary;
        let rows = self.rows.iter().enumerate().map(|(i, row)| {
            let id = row.id;
            let errors: Vec<String> = row
                .name_error
                .iter()
                .chain(row.lufs_error.iter())
                .cloned()
                .collect();
            let highlight = (!errors.is_empty()).then(|| cx.theme().danger.opacity(0.08));
            let dragged = DraggedAsset {
                id,
                from: i,
                index_label: format!("{}", i + 1).into(),
                name: row.name.read(cx).value(),
            };
            let handle = div()
                .id(("grip", i))
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded_sm()
                .cursor_grab()
                .hover(|s| s.bg(cx.theme().accent))
                .tooltip(|window, cx| Tooltip::new(HANDLE_TOOLTIP).build(window, cx))
                .child(grip_dots(cx.theme().muted_foreground))
                .on_drag(dragged, |d, _, _, cx| cx.new(|_| DragPreview(d.clone())));
            let remove = Button::new(("remove", i))
                .xsmall()
                .danger()
                .outline()
                .label("Remove")
                .on_click(
                    cx.listener(move |this, _, window, cx| this.remove_asset(id, window, cx)),
                );

            let is_dragged = reorder.is_some_and(|(d, _)| d == id);
            let line = reorder
                .and_then(|(d, slot)| {
                    let from = self.rows.iter().position(|r| r.id == d)?;
                    target_index(from, slot)?;
                    Some(slot)
                })
                .and_then(|slot| {
                    if slot == i {
                        Some(div().top(px(-1.)))
                    } else if slot == count && i + 1 == count {
                        Some(div().bottom(px(-1.)))
                    } else {
                        None
                    }
                })
                .map(|edge| edge.absolute().left_0().right_0().h(px(2.)).bg(primary));

            v_flex()
                .relative()
                .key_context(ROW_CONTEXT)
                .on_action(cx.listener(move |this, _: &MoveAssetUp, window, cx| {
                    this.nudge_asset(id, true, window, cx)
                }))
                .on_action(cx.listener(move |this, _: &MoveAssetDown, window, cx| {
                    this.nudge_asset(id, false, window, cx)
                }))
                .on_drag_move(cx.listener(
                    move |this, e: &gpui::DragMoveEvent<DraggedAsset>, _, cx| {
                        let pos = e.event.position;
                        if !e.bounds.contains(&pos) {
                            return;
                        }
                        let slot = if pos.y < e.bounds.center().y {
                            i
                        } else {
                            i + 1
                        };
                        let next = Some((e.drag(cx).id, slot));
                        if this.reorder != next {
                            this.reorder = next;
                            cx.notify();
                        }
                    },
                ))
                .when(is_dragged, |d| d.opacity(0.4))
                .child(widgets::table_row(
                    i,
                    vec![
                        cell(handle, COLS[0].1).into_any_element(),
                        cell(
                            widgets::tabular(div())
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{}", i + 1)),
                            COLS[1].1,
                        )
                        .into_any_element(),
                        cell(Input::new(&row.name).small(), COLS[2].1).into_any_element(),
                        cell(Input::new(&row.lufs).small(), COLS[3].1).into_any_element(),
                        cell(remove, COLS[4].1).into_any_element(),
                    ],
                    highlight,
                    cx,
                ))
                .children(
                    errors
                        .into_iter()
                        .map(|e| div().pl(px(64.)).pb_1().child(widgets::error_text(e, cx))),
                )
                .children(line)
        });

        widgets::section("Assets", cx)
            .child(widgets::muted(
                "In marker order: asset 1 takes the first In/Out pair, asset 2 the second, and so on. \
                 Drag the handle to reorder.",
                cx,
            ))
            .child(
                v_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .on_drop(cx.listener(|this, d: &DraggedAsset, window, cx| {
                        this.drop_asset(d, window, cx)
                    }))
                    .child(widgets::header_row(&COLS, cx))
                    .children(rows)
                    .when(count == 0, |d| {
                        d.child(div().p_2().child(widgets::muted(
                            "No assets yet. Add them one at a time, paste a list, or create them from MIDI markers below.",
                            cx,
                        )))
                    }),
            )
            .children(
                self.table_notice
                    .clone()
                    .map(|m| widgets::muted(m, cx)),
            )
            .children(self.table_error.clone().map(|e| widgets::error_text(e, cx)))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("add-asset")
                            .small()
                            .icon(IconName::Plus)
                            .label("Add asset")
                            .tooltip_with_action("Add asset", &AddAsset, None)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.add_asset(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("paste-assets")
                            .small()
                            .ghost()
                            .icon(Icon::default().path(assets::ICON_CLIPBOARD))
                            .label("Paste list")
                            .tooltip(
                                "Add one asset per line from the clipboard. \
                                 Add a tab or comma and a number to set its target LUFS.",
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.paste_assets(window, cx)),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::target_index;

    #[test]
    fn slots_next_to_the_row_are_no_ops() {
        assert_eq!(target_index(2, 2), None);
        assert_eq!(target_index(2, 3), None);
    }

    #[test]
    fn moving_down_accounts_for_the_removed_row() {
        assert_eq!(target_index(0, 3), Some(2));
        assert_eq!(target_index(1, 4), Some(3));
    }

    #[test]
    fn moving_up_lands_on_the_slot() {
        assert_eq!(target_index(3, 0), Some(0));
        assert_eq!(target_index(3, 1), Some(1));
    }
}
