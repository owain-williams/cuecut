//! Project list with New / Duplicate / Delete.
use gpui::{div, prelude::*, px, Context, FontWeight};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex, v_flex, ActiveTheme, Disableable, Sizable,
};

use super::{app_view::AppView, widgets};

impl AppView {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_selection = self.selected.is_some();
        let items = self.projects.iter().enumerate().map(|(i, p)| {
            let id = p.id;
            let selected = self.selected == Some(id);
            let theme = cx.theme();
            div()
                .id(("project", i))
                .px_3()
                .py_2()
                .rounded_md()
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
                .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
        });

        v_flex()
            .w(px(250.))
            .flex_none()
            .h_full()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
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
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.new_project(window, cx)
                                    })),
                            )
                            .child(
                                Button::new("duplicate-project")
                                    .small()
                                    .label("Duplicate")
                                    .disabled(!has_selection)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.duplicate_selected(window, cx)
                                    })),
                            )
                            .child(
                                Button::new("delete-project")
                                    .danger()
                                    .small()
                                    .label("Delete")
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
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .gap_1()
                    .children(items)
                    .when(self.projects.is_empty(), |d| {
                        d.child(div().p_2().child(widgets::muted("No projects yet.", cx)))
                    }),
            )
    }
}
