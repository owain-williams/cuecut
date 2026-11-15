//! Project details: name, asset prefix, output folder, Save.
use super::{PickTarget, ProjectEditor};
use crate::views::widgets;
use gpui::{div, prelude::*, px, Context};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex,
    input::Input,
    ActiveTheme, Sizable,
};

impl ProjectEditor {
    pub(super) fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let example = self
            .project
            .assets()
            .first()
            .map(|a| self.project.output_file_name(a))
            .unwrap_or_else(|| {
                let sep = if self.project.asset_prefix().as_str().is_empty() {
                    ""
                } else {
                    "_"
                };
                format!("{}{sep}<asset>.wav", self.project.asset_prefix().as_str())
            });
        let output_dir = self.project.output_dir().display().to_string();

        let save_label = if self.dirty { "Save •" } else { "Save" };
        let status = self.status.clone().map(|s| match s {
            Ok(m) => div().text_sm().text_color(cx.theme().success).child(m),
            Err(m) => widgets::error_text(m, cx).text_sm(),
        });

        widgets::section("Project", cx)
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(
                        widgets::field(
                            "Name",
                            Input::new(&self.name_input),
                            self.name_error.as_ref(),
                            cx,
                        )
                        .flex_1(),
                    )
                    .child(
                        widgets::field(
                            "Asset prefix",
                            Input::new(&self.prefix_input),
                            self.prefix_error.as_ref(),
                            cx,
                        )
                        .flex_1(),
                    ),
            )
            .child(widgets::muted(format!("Files are named like: {example}"), cx).text_xs())
            .child(widgets::field(
                "Output folder",
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(cx.theme().input)
                            .text_sm()
                            .overflow_hidden()
                            .child(if output_dir.is_empty() {
                                "(not set)".to_string()
                            } else {
                                output_dir
                            }),
                    )
                    .child(
                        Button::new("pick-output")
                            .small()
                            .label("Choose…")
                            .on_click(
                                cx.listener(|this, _, _, cx| this.pick(PickTarget::OutputDir, cx)),
                            ),
                    ),
                None,
                cx,
            ))
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Button::new("save-project")
                            .primary()
                            .label(save_label)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    )
                    .children(status),
            )
    }
}
