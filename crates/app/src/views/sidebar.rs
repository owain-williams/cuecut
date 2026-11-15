//! Brand header, project list (keyboard navigable) and New / Duplicate / Delete.
use crate::{actions, assets};
use gpui::{div, img, prelude::*, px, Context, FontWeight, Window};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex, v_flex, ActiveTheme, Disableable, Sizable,
};

use super::{
    app_view::{AppView, PROJECT_LIST_CONTEXT},
    widgets,
};

/// Logomark is 773x682 px; shown 20 px tall.
const LOGO_H: f32 = 20.;
const LOGO_W: f32 = LOGO_H * 773. / 682.;

impl AppView {
    pub(super) fn render_sidebar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_selection = self.selected.is_some();
        let list_focused = self.list_focus.is_focused(window);
        let cursor = self.cursor_index();
        let items = self.projects.iter().enumerate().map(|(i, p)| {
            let id = p.id;
            let selected = self.selected == Some(id);
            let show_ring = list_focused && cursor == Some(i);
            let theme = cx.theme();
            div()
                .id(("project", i))
                .px_3()
                .py_2()
                .rounded_md()
                .border_2()
                .border_color(if show_ring {
                    theme.ring
                } else {
                    theme.transparent
                })
                .cursor_pointer()
                .when(selected, |d| {
                    d.bg(theme.sidebar_accent)
                        .text_color(theme.sidebar_accent_foreground)
                })
                .when(!selected, |d| d.hover(|s| s.bg(theme.list_hover)))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(p.name.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "{} asset{}",
                            p.asset_count,
                            if p.asset_count == 1 { "" } else { "s" }
                        )),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.cursor = Some(i);
                    window.focus(&this.list_focus);
                    this.select(id, window, cx)
                }))
        });

        let logo = if cx.theme().is_dark() {
            assets::LOGOMARK_OFFWHITE
        } else {
            assets::LOGOMARK_BLACK
        };

        v_flex()
            .w(px(268.))
            .flex_none()
            .h_full()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                h_flex()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .gap_2()
                    .items_center()
                    .child(img(logo).w(px(LOGO_W)).h(px(LOGO_H)).flex_none())
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Asset Slicer"),
                    ),
            )
            .child(
                v_flex()
                    .p_3()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Projects"),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("new-project")
                                    .primary()
                                    .small()
                                    .label("New")
                                    .tooltip_with_action("New project", &actions::NewProject, None)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.new_project(window, cx)
                                    })),
                            )
                            .child(
                                Button::new("duplicate-project")
                                    .small()
                                    .label("Duplicate")
                                    .tooltip_with_action(
                                        "Duplicate project",
                                        &actions::DuplicateProject,
                                        None,
                                    )
                                    .disabled(!has_selection)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.duplicate_selected(window, cx)
                                    })),
                            )
                            .child(
                                // Outline + danger: destructive, but never mistaken for
                                // the filled brand-red primary buttons.
                                Button::new("delete-project")
                                    .danger()
                                    .outline()
                                    .small()
                                    .label("Delete…")
                                    .tooltip_with_action(
                                        "Delete project",
                                        &actions::DeleteProject,
                                        None,
                                    )
                                    .disabled(!has_selection)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.delete_selected(window, cx)
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .id("project-list")
                    .key_context(PROJECT_LIST_CONTEXT)
                    .track_focus(&self.list_focus)
                    .on_action(cx.listener(Self::on_select_prev))
                    .on_action(cx.listener(Self::on_select_next))
                    .on_action(cx.listener(Self::on_open_selected))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .pb_2()
                    .gap_1()
                    .children(items)
                    .when(self.projects.is_empty(), |d| {
                        d.child(div().p_2().child(widgets::muted("No projects yet.", cx)))
                    }),
            )
    }
}
