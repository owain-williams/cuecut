//! Marker picker: one row per MIDI marker (time order) with a checkbox, the label
//! (asset prefix de-emphasised) and, once checked, its In/Out role and pair number.
//! Above it: the selection count, whether it forms valid regions and why the markers
//! were pre-checked. Below it: the offer to create assets from the selection.
use super::ProjectEditor;
use crate::{
    state::preview::{CreateOffer, MarkerPicker, MarkerRow, Tone},
    theme,
    views::widgets::{self, cell},
};
use domain::MarkerRole;
use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, Window};
use gpui_component::{
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    tag::Tag,
    v_flex, ActiveTheme, Disableable, Sizable,
};

const COLS: [(&str, Option<f32>); 4] = [
    ("", Some(32.)),
    ("Time", Some(96.)),
    ("Marker label", None),
    ("Pair", Some(128.)),
];

/// The list scrolls past this height so long MIDI files don't push Process off-screen.
const LIST_MAX_H: f32 = 300.;

gpui::actions!(marker_list, [MarkerUp, MarkerDown, MarkerToggle]);

/// Key context of the marker list: one tab stop, moved through with the arrow keys.
const LIST_CONTEXT: &str = "MarkerList";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("up", MarkerUp, Some(LIST_CONTEXT)),
        gpui::KeyBinding::new("down", MarkerDown, Some(LIST_CONTEXT)),
        gpui::KeyBinding::new("space", MarkerToggle, Some(LIST_CONTEXT)),
        gpui::KeyBinding::new("enter", MarkerToggle, Some(LIST_CONTEXT)),
    ]);
}

/// Inferred names shown in the create offer before the rest collapse to "+N more".
const MAX_NAMES_SHOWN: usize = 24;

impl ProjectEditor {
    pub(super) fn render_marker_picker(
        &self,
        picker: &MarkerPicker,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if picker.selection.is_empty() {
            return widgets::error_text(
                "This MIDI file has no markers. Add markers in your DAW, export the MIDI again, then choose it.",
                cx,
            )
                .text_sm()
                .into_any_element();
        }
        let prefix = self.project.asset_prefix();
        let assets = self.project.assets();
        let running = self.run.is_running();
        let validity = picker.validity();
        // Teal is reserved for "on target"; a valid selection is just stated plainly.
        let validity_color = match validity.tone() {
            Tone::Neutral => cx.theme().muted_foreground,
            Tone::Ok => cx.theme().foreground,
            Tone::Problem => cx.theme().danger,
        };

        let toolbar = h_flex()
            .gap_1()
            .child(
                Button::new("markers-suggest")
                    .small()
                    .label("Use suggestion")
                    .tooltip("Re-check the best guess for the current prefix and assets")
                    .disabled(running || !picker.suggestion_differs(prefix, assets))
                    .on_click(cx.listener(|this, _, _, cx| this.use_suggestion(cx))),
            )
            .child(
                Button::new("markers-all")
                    .small()
                    .ghost()
                    .label("Check all")
                    .disabled(running || picker.selection.checked_count() == picker.selection.len())
                    .on_click(
                        cx.listener(|this, _, _, cx| this.edit_selection(cx, |p| p.select_all())),
                    ),
            )
            .child(
                Button::new("markers-clear")
                    .small()
                    .ghost()
                    .label("Uncheck all")
                    .disabled(running || picker.selection.checked_count() == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.edit_selection(cx, |p| p.clear()))),
            );

        let inline_validity = validity.tone() == Tone::Ok;
        let status = v_flex()
            .gap_0p5()
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .text_sm()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(picker.count_text()),
                    )
                    // "3 regions" fits inline; guidance and errors get their own line
                    // so a wrapped sentence never trails a dangling separator.
                    .when(inline_validity, |d| {
                        d.child(div().text_color(cx.theme().muted_foreground).child("·"))
                            .child(div().text_color(validity_color).child(validity.text()))
                    }),
            )
            .when(!inline_validity, |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(validity_color)
                        .child(validity.text()),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(picker.basis_text()),
            );

        let list_focused = self.marker_list_focused;
        let rows: Vec<AnyElement> = picker
            .rows(prefix)
            .into_iter()
            .map(|row| self.render_marker_row(row, running, list_focused, cx))
            .collect();

        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .justify_between()
                    .child(status.flex_1().min_w_0())
                    .child(toolbar.flex_none()),
            )
            .child(
                v_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(widgets::header_row(&COLS, cx))
                    .child(
                        // Rows are direct children so the cursor can be scrolled into view.
                        v_flex()
                            .id("marker-list")
                            .key_context(LIST_CONTEXT)
                            .track_focus(&self.marker_focus)
                            .on_action(cx.listener(|this, _: &MarkerUp, _, cx| {
                                this.move_marker_cursor(-1, cx)
                            }))
                            .on_action(cx.listener(|this, _: &MarkerDown, _, cx| {
                                this.move_marker_cursor(1, cx)
                            }))
                            .on_action(cx.listener(|this, _: &MarkerToggle, _, cx| {
                                this.toggle_cursor_marker(cx)
                            }))
                            .max_h(px(LIST_MAX_H))
                            .overflow_y_scroll()
                            .track_scroll(&self.marker_scroll)
                            .children(rows),
                    ),
            )
            .children(self.render_create_offer(picker, cx))
            .into_any_element()
    }

    fn render_marker_row(
        &self,
        row: MarkerRow,
        running: bool,
        list_focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let i = row.index;
        let theme = cx.theme();
        // Unchecked rows recede through colour and weight, never below AA contrast.
        let (fg, prefix_fg) = if row.checked {
            (theme.foreground, theme.muted_foreground)
        } else {
            (theme.muted_foreground, theme.muted_foreground)
        };
        let ring = (list_focused && self.marker_cursor == Some(i)).then_some(theme.ring);
        let problem = row.badge.as_ref().is_some_and(|b| b.problem);
        let highlight = problem.then(|| theme.danger.opacity(theme::DANGER_ROW_ALPHA));
        let hover_bg = theme.list_hover;

        let entity = cx.entity().downgrade();
        // Not a tab stop: the list is one stop, moved through with ↑ / ↓ and Space.
        let checkbox = Checkbox::new(("marker-check", i))
            .checked(row.checked)
            .tab_stop(false)
            .disabled(running)
            .on_click(move |_, _, cx| {
                // The row toggles on click too; don't let this click reach it.
                cx.stop_propagation();
                entity.update(cx, |this, cx| this.toggle_marker(i, cx)).ok();
            });

        let label = h_flex()
            .min_w_0()
            .overflow_hidden()
            .children(
                row.prefix_part
                    .map(|p| div().flex_none().text_color(prefix_fg).child(p)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(fg)
                    .when(row.checked, |d| d.font_weight(FontWeight::MEDIUM))
                    .child(row.rest),
            );

        let badge: AnyElement = match row.badge {
            None => div().into_any_element(),
            Some(b) => {
                // Problems are crimson outlines (never filled danger); otherwise In is
                // filled and Out outlined, so a pair reads as a bracket.
                let tag = if b.problem {
                    Tag::danger().outline()
                } else if b.role == MarkerRole::Out {
                    Tag::secondary().outline()
                } else {
                    Tag::secondary()
                };
                // Wrapped so the tag hugs its text instead of filling the column.
                h_flex().child(tag.small().child(b.text)).into_any_element()
            }
        };

        widgets::table_row(
            i,
            vec![
                cell(checkbox, COLS[0].1).into_any_element(),
                cell(
                    widgets::tabular(div()).text_color(fg).child(row.time),
                    COLS[1].1,
                )
                .into_any_element(),
                cell(label, COLS[2].1).into_any_element(),
                cell(badge, COLS[3].1).into_any_element(),
            ],
            highlight,
            cx,
        )
        .id(("marker-row", i))
        .border_1()
        .border_color(ring.unwrap_or(gpui::transparent_black()))
        .when(!running, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.marker_focus);
                    this.toggle_marker(i, cx)
                }))
        })
        .into_any_element()
    }

    /// "Create N assets from checked markers": inline (never a modal), prominent when
    /// the project has no assets, a quiet expandable link when its assets don't match.
    fn render_create_offer(
        &self,
        picker: &MarkerPicker,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let offer = picker.create_offer(self.project.asset_prefix(), self.project.assets())?;
        let running = self.run.is_running();
        if !offer.prominent && !self.create_offer_open {
            return Some(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        widgets::muted(
                            "None of this project's asset names match these markers.",
                            cx,
                        )
                        .text_xs(),
                    )
                    .child(
                        Button::new("create-offer-open")
                            .xsmall()
                            .ghost()
                            .label(format!("{}…", offer.action_label()))
                            .disabled(running)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.create_offer_open = true;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }
        Some(self.render_offer_panel(&offer, running, cx))
    }

    fn render_offer_panel(
        &self,
        offer: &CreateOffer,
        running: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let n = offer.names.len();
        let (title, detail) = if offer.prominent {
            (
                "This project has no assets yet",
                format!(
                    "Create one asset per checked pair, named from its marker labels (target {} LUFS, editable later):",
                    crate::state::format::lufs(super::DEFAULT_TARGET_LUFS)
                ),
            )
        } else {
            (
                "Add assets from the checked markers",
                format!(
                    "These are added after the existing {} asset{}:",
                    self.project.assets().len(),
                    if self.project.assets().len() == 1 {
                        ""
                    } else {
                        "s"
                    }
                ),
            )
        };
        let shown = offer.names.iter().take(MAX_NAMES_SHOWN);
        let more = n.saturating_sub(MAX_NAMES_SHOWN);
        let confirm = Button::new("create-assets")
            .small()
            .label(offer.action_label())
            .disabled(running)
            .on_click(cx.listener(|this, _, window: &mut Window, cx| {
                this.create_assets_from_selection(window, cx)
            }));
        let confirm = if offer.prominent {
            confirm.primary()
        } else {
            confirm
        };

        v_flex()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(widgets::muted(detail, cx).text_xs())
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .children(
                        shown
                            .map(|name| Tag::outline(Tag::secondary()).small().child(name.clone())),
                    )
                    .when(more > 0, |d| {
                        d.child(widgets::muted(format!("+{more} more"), cx).text_xs())
                    }),
            )
            .children(
                self.create_error
                    .clone()
                    .map(|e| widgets::error_text(e, cx)),
            )
            .child(h_flex().gap_2().child(confirm).when(!offer.prominent, |d| {
                d.child(
                    Button::new("create-offer-cancel")
                        .small()
                        .ghost()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.create_offer_open = false;
                            this.create_error = None;
                            cx.notify();
                        })),
                )
            }))
            .into_any_element()
    }
}
