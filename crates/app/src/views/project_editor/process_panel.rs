//! Process section: input file pickers, MIDI preview, run + progress, final report.
use super::{PickTarget, ProjectEditor};
use crate::state::{
    format,
    preview::{build_table, MarkerPreview},
    process::{report_rows, report_summary, RunStatus},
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

const REPORT_COLS: [(&str, Option<f32>); 8] = [
    ("Asset", None),
    ("In", Some(90.)),
    ("Out", Some(90.)),
    ("Measured", Some(80.)),
    ("Gain dB", Some(80.)),
    ("Final", Some(70.)),
    ("Target", Some(70.)),
    ("Notes", None),
];

/// Label for the button that opens the output folder in the platform file manager.
const REVEAL_LABEL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else if cfg!(target_os = "windows") {
    "Show in Explorer"
} else {
    "Show in Files"
};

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

        let hint = if self.midi_path.is_none() || self.wav_path.is_none() {
            Some("Choose a MIDI file and a WAV file to process.")
        } else if self.has_errors() {
            Some("Fix the highlighted project fields first.")
        } else {
            None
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
        let regions = match preview {
            MarkerPreview::Error(e) => {
                return widgets::error_text(format!("MIDI problem: {e}"), cx)
                    .text_sm()
                    .into_any_element()
            }
            MarkerPreview::Regions(r) => r,
        };
        let table = build_table(regions, self.project.assets());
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
                        "Detected regions: {}  ·  Assets: {}",
                        regions.len(),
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
                let warn_bg = cx.theme().warning.opacity(theme::WARNING_ROW_ALPHA);
                let danger_bg = cx.theme().danger.opacity(theme::DANGER_ROW_ALPHA);
                let rows = report_rows(report).into_iter().enumerate().map(|(i, r)| {
                    let (note, bg): (AnyElement, _) = match (&r.failure, r.clipped) {
                        (Some(reason), _) => (
                            div()
                                .text_color(cx.theme().danger)
                                .child(format!("Failed: {reason}"))
                                .into_any_element(),
                            Some(danger_bg),
                        ),
                        (None, true) => (
                            div()
                                .text_color(cx.theme().warning)
                                .child("⚠ Clipped (peak > 0 dBFS)")
                                .into_any_element(),
                            Some(warn_bg),
                        ),
                        (None, false) => (div().child("OK").into_any_element(), None),
                    };
                    widgets::table_row(
                        i,
                        vec![
                            cell(r.asset, REPORT_COLS[0].1).into_any_element(),
                            cell(r.in_s, REPORT_COLS[1].1).into_any_element(),
                            cell(r.out_s, REPORT_COLS[2].1).into_any_element(),
                            cell(r.measured, REPORT_COLS[3].1).into_any_element(),
                            cell(r.gain, REPORT_COLS[4].1).into_any_element(),
                            cell(r.final_lufs, REPORT_COLS[5].1).into_any_element(),
                            cell(r.target, REPORT_COLS[6].1).into_any_element(),
                            cell(note, REPORT_COLS[7].1).into_any_element(),
                        ],
                        bg,
                        cx,
                    )
                });
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("Done: {}", report_summary(report))),
                            )
                            .child(
                                Button::new("reveal-output")
                                    .small()
                                    .label(REVEAL_LABEL)
                                    .tooltip(self.project.output_dir().display().to_string())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.reveal_path(this.project.output_dir())
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .rounded_md()
                            .border_1()
                            .border_color(cx.theme().border)
                            .overflow_hidden()
                            .child(widgets::header_row(&REPORT_COLS, cx))
                            .children(rows),
                    )
                    .into_any_element()
            }
        }
    }
}
