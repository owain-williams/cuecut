//! Process section: input file pickers, marker picker, region → asset preview of the
//! checked markers, run + progress, final report.
use super::{results_screen::REVEAL_LABEL, PickTarget, ProjectEditor};
use crate::state::{
    format,
    preview::{MarkerPicker, MarkerPreview},
    process::{result_rows, ResultCounts, RunStatus},
};
use crate::{
    actions::ProcessProject,
    theme,
    views::widgets::{self, cell},
};
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex,
    progress::Progress,
    v_flex, ActiveTheme, Disableable, Sizable,
};
use std::path::PathBuf;

const PREVIEW_COLS: [(&str, Option<f32>); 6] = [
    ("#", Some(32.)),
    ("In", Some(100.)),
    ("Out", Some(100.)),
    ("Length", Some(100.)),
    ("Marker label", None),
    ("→ Asset", None),
];

impl ProjectEditor {
    pub(super) fn render_process_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = |id: &'static str,
                      label: &'static str,
                      path: &Option<PathBuf>,
                      target: PickTarget,
                      cx: &mut Context<Self>| {
            let error = self
                .pick_error
                .as_ref()
                .filter(|(t, _)| *t == target)
                .map(|(_, e)| e.clone());
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(50.)).flex_none().text_sm().child(label))
                        .child(
                            widgets::path_label(
                                (id, 0usize),
                                path.as_deref(),
                                "No file chosen",
                                cx,
                            )
                            .flex_1(),
                        )
                        .child(
                            Button::new(id)
                                .small()
                                .label("Choose…")
                                .disabled(self.run.is_running())
                                .on_click(cx.listener(move |this, _, _, cx| this.pick(target, cx))),
                        ),
                )
                .children(error.map(|e| widgets::error_text(e, cx).pl(px(58.))))
        };

        let hint: Option<String> = if self.midi_path.is_none() || self.wav_path.is_none() {
            Some("Choose a MIDI file and a WAV file to process.".into())
        } else if self.has_errors() {
            Some("Fix the highlighted project fields first.".into())
        } else {
            self.selection_blocker()
        };

        widgets::section("Process", cx)
            .child(picker(
                "pick-midi",
                "MIDI",
                &self.midi_path,
                PickTarget::Midi,
                cx,
            ))
            .child(picker(
                "pick-wav",
                "WAV",
                &self.wav_path,
                PickTarget::Wav,
                cx,
            ))
            .child(self.render_preview(cx))
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Button::new("process")
                            .primary()
                            .label("Process")
                            .loading(self.run.is_running())
                            .disabled(!self.can_process())
                            .tooltip_with_action("Process", &ProcessProject, None)
                            .on_click(cx.listener(|this, _, window, cx| this.process(window, cx))),
                    )
                    .children(hint.map(|h| widgets::muted(h, cx))),
            )
            .child(self.render_run_status(cx))
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.preview_loading {
            return widgets::muted("Reading markers…", cx).into_any_element();
        }
        let Some(preview) = &self.preview else {
            return div().into_any_element();
        };
        let picker = match preview {
            MarkerPreview::Error(e) => {
                return widgets::error_text(format!("MIDI problem: {e}"), cx)
                    .text_sm()
                    .into_any_element()
            }
            MarkerPreview::Loaded(p) => p,
        };
        v_flex()
            .gap_3()
            .child(self.render_marker_picker(picker, cx))
            .children(self.render_region_table(picker, cx))
            .into_any_element()
    }

    /// Region → asset mapping for the checked markers only (what Process slices).
    /// Hidden while the selection does not form valid regions; the status line says why.
    fn render_region_table(
        &self,
        picker: &MarkerPicker,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // With no assets the create offer above is the next step; a table of
        // "no asset" rows would only repeat it.
        if self.project.assets().is_empty() {
            return None;
        }
        let table = picker.table(self.project.assets())?;
        let regions = table.rows.iter().filter(|r| r.region.is_some()).count();
        let danger_bg = cx.theme().danger.opacity(theme::DANGER_ROW_ALPHA);
        let rows = table.rows.iter().map(|row| {
            let missing = |s: &str| div().text_color(cx.theme().danger).child(s.to_string());
            let (start, end, len, label): (AnyElement, AnyElement, AnyElement, AnyElement) =
                match &row.region {
                    Some(r) => (
                        format::seconds(r.start.value()).into_any_element(),
                        format::seconds(r.end.value()).into_any_element(),
                        format::seconds(r.duration()).into_any_element(),
                        r.label.clone().into_any_element(),
                    ),
                    None => (
                        missing("no region").into_any_element(),
                        div().into_any_element(),
                        div().into_any_element(),
                        div().into_any_element(),
                    ),
                };
            let asset = match &row.asset_name {
                Some(n) => n.clone().into_any_element(),
                None => missing("no asset (ignored)").into_any_element(),
            };
            widgets::table_row(
                row.index,
                vec![
                    cell(format!("{}", row.index + 1), PREVIEW_COLS[0].1).into_any_element(),
                    cell(start, PREVIEW_COLS[1].1).into_any_element(),
                    cell(end, PREVIEW_COLS[2].1).into_any_element(),
                    cell(len, PREVIEW_COLS[3].1).into_any_element(),
                    cell(label, PREVIEW_COLS[4].1).into_any_element(),
                    cell(asset, PREVIEW_COLS[5].1).into_any_element(),
                ],
                row.is_unmatched().then_some(danger_bg),
                cx,
            )
        });
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!(
                        "Selected regions: {}  ·  Assets: {}",
                        regions,
                        self.project.assets().len()
                    )),
            )
            .children(table.mismatch.map(|m| widgets::error_text(m, cx).text_sm()))
            .child(
                v_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(widgets::header_row(&PREVIEW_COLS, cx))
                    .children(rows),
            )
            .into_any_element()
            .into()
    }

    fn render_run_status(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.run {
            RunStatus::Idle => div().into_any_element(),
            RunStatus::Running(_) => v_flex()
                .gap_1()
                .child(widgets::muted(
                    self.run.progress_text().unwrap_or_default(),
                    cx,
                ))
                .child(Progress::new().value(self.run.fraction() * 100.0))
                .into_any_element(),
            RunStatus::Aborted(e) => {
                widgets::error_text(format!("Processing stopped, nothing was written: {e}"), cx)
                    .text_sm()
                    .into_any_element()
            }
            RunStatus::Finished(report) => {
                let counts = ResultCounts::of(&result_rows(report));
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("Last run: {}", counts.summary())),
                    )
                    .child(
                        Button::new("open-results")
                            .small()
                            .label("View results")
                            .on_click(cx.listener(|this, _, _, cx| this.open_results(cx))),
                    )
                    .child(
                        Button::new("reveal-output")
                            .small()
                            .ghost()
                            .label(REVEAL_LABEL)
                            .tooltip(self.project.output_dir().display().to_string())
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.reveal_path(this.project.output_dir())
                            })),
                    )
                    .into_any_element()
            }
        }
    }
}
