//! Confirmation screen shown after a run: every file that was sliced, with the
//! loudness measured by reading the written file back from disk.
use super::{ProjectEditor, RESULTS_CONTEXT};
use crate::{
    assets,
    state::process::{
        deviation, problems_first, result_rows, ResultCounts, ResultRow, ResultStatus, Verdict,
        ON_TARGET_TOLERANCE_LU,
    },
    theme,
    views::widgets::{self, tabular},
};
use application::ProcessReport;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight, Hsla, SharedString};
use gpui_component::{
    button::{Button, ButtonVariants},
    h_flex,
    tooltip::Tooltip,
    v_flex, ActiveTheme, Icon, Sizable,
};

/// `(title, width, numeric)`; `None` width flexes. Numeric columns are right-aligned.
const COLS: [(&str, Option<f32>, bool); 8] = [
    ("File", None, false),
    ("Length", Some(72.), true),
    ("Source LUFS", Some(96.), true),
    ("Gain dB", Some(64.), true),
    ("Measured LUFS", Some(104.), true),
    ("Target", Some(60.), true),
    ("Deviation", Some(148.), false),
    ("Status", Some(116.), false),
];

/// The deviation meter spans target ± this many LU; readings beyond it sit at the edge.
const METER_RANGE_LU: f64 = 3.0;
const METER_WIDTH: f32 = 72.;
const METER_DOT: f32 = 8.;

/// Reveal-in-file-manager label, per platform.
pub(super) const REVEAL_LABEL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else if cfg!(target_os = "windows") {
    "Show in Explorer"
} else {
    "Show in Files"
};

fn col(i: usize, content: impl IntoElement) -> Div {
    let (_, width, numeric) = COLS[i];
    let c = widgets::cell(content, width).px_2();
    if numeric {
        tabular(c.text_right())
    } else {
        c
    }
}

fn status_icon(path: &'static str, color: Hsla) -> Icon {
    Icon::default().path(path).text_color(color).small()
}

/// Icon, colour and label for a status.
fn status_parts(status: &ResultStatus, cx: &gpui::App) -> (&'static str, Hsla, &'static str) {
    let t = cx.theme();
    match status {
        ResultStatus::OnTarget => (assets::ICON_ON_TARGET, t.success, "On target"),
        ResultStatus::OffTarget => (assets::ICON_OFF_TARGET, t.warning, "Off target"),
        ResultStatus::Clipped => (assets::ICON_CLIPPED, t.warning, "Clipped"),
        ResultStatus::Failed(_) => (assets::ICON_FAILED, t.danger, "Failed"),
        // Neutral: a choice the user made, not an outcome to judge.
        ResultStatus::AsRecorded => (assets::ICON_AS_RECORDED, t.muted_foreground, "As recorded"),
    }
}

/// Horizontal scale centred on the target: a shaded on-target band, a centre tick,
/// and a dot at the measured deviation.
fn meter(lu: f64, color: Hsla, cx: &gpui::App) -> Div {
    let x = |v: f64| {
        let f = (v.clamp(-METER_RANGE_LU, METER_RANGE_LU) + METER_RANGE_LU) / (2. * METER_RANGE_LU);
        f as f32 * METER_WIDTH
    };
    let band_l = x(-ON_TARGET_TOLERANCE_LU);
    let band_w = x(ON_TARGET_TOLERANCE_LU) - band_l;
    let border = cx.theme().border;
    div()
        .relative()
        .flex_none()
        .w(px(METER_WIDTH))
        .h(px(12.))
        // Track
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(5.5))
                .h(px(1.))
                .bg(border),
        )
        // Tolerance band
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(band_l))
                .w(px(band_w))
                .rounded_sm()
                .bg(cx.theme().success.opacity(0.3)),
        )
        // Target tick
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(METER_WIDTH / 2. - 0.5))
                .w(px(1.))
                .bg(cx.theme().muted_foreground),
        )
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(x(lu) - METER_DOT / 2.))
                .size(px(METER_DOT))
                .rounded_full()
                .bg(color)
                .border_1()
                .border_color(cx.theme().background),
        )
}

impl ProjectEditor {
    pub(super) fn render_results(
        &self,
        report: &ProcessReport,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = result_rows(report);
        let counts = ResultCounts::of_report(report, &rows);
        let output_dir = self.project.output_dir().to_path_buf();

        let count_items = [
            (counts.on_target, ResultStatus::OnTarget, "on target"),
            (counts.off_target, ResultStatus::OffTarget, "off target"),
            (counts.clipped, ResultStatus::Clipped, "clipped"),
            (counts.failed, ResultStatus::Failed(String::new()), "failed"),
            (counts.as_recorded, ResultStatus::AsRecorded, "as recorded"),
        ]
        .into_iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, status, label)| {
            let (icon, color, _) = status_parts(&status, cx);
            h_flex()
                .gap_1p5()
                .items_center()
                .child(status_icon(icon, color))
                .child(tabular(div().font_weight(FontWeight::MEDIUM)).child(format!("{n} {label}")))
        })
        .collect::<Vec<_>>();
        let headline = self.render_headline(&counts, cx);

        let header =
            v_flex()
                .flex_none()
                .px_6()
                .pt_6()
                .pb_4()
                .gap_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .gap_4()
                        .items_start()
                        .justify_between()
                        .child(v_flex().min_w_0().gap_1().child(headline).child(
                            widgets::path_label("results-output-dir", Some(&output_dir), "", cx),
                        ))
                        .child(
                            h_flex()
                                .flex_none()
                                .gap_2()
                                .child(
                                    Button::new("results-reveal")
                                        .outline()
                                        .icon(Icon::default().path(assets::ICON_FOLDER_OPEN))
                                        .label(REVEAL_LABEL)
                                        .tooltip(output_dir.display().to_string())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.reveal_path(this.project.output_dir())
                                        })),
                                )
                                .child(
                                    Button::new("results-done")
                                        .primary()
                                        .label("Done")
                                        .tooltip("Back to the project (Esc)")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.close_results(cx)),
                                        ),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .items_center()
                        .text_sm()
                        .children(count_items)
                        .when(
                            counts.problems() > 0 && counts.on_target + counts.as_recorded > 0,
                            |d| {
                                let label = if self.results_problems_first {
                                    "Show in asset order"
                                } else {
                                    "Show problems first"
                                };
                                d.child(
                                    Button::new("results-order")
                                        .small()
                                        .ghost()
                                        .label(label)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.results_problems_first =
                                                !this.results_problems_first;
                                            cx.notify();
                                        })),
                                )
                            },
                        ),
                )
                .child(
                    widgets::muted(
                        format!(
                    "Measured by reading each written file back from disk (EBU R128 integrated \
                     loudness). On target means within ±{ON_TARGET_TOLERANCE_LU} LU.{}",
                    if counts.as_recorded > 0 {
                        " As recorded files had normalisation off and were written without gain."
                    } else {
                        ""
                    }
                ),
                        cx,
                    )
                    .text_xs(),
                );

        let head = h_flex()
            .py_1p5()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().table_head_foreground)
            .bg(cx.theme().table_head)
            .border_b_1()
            .border_color(cx.theme().border)
            .children((0..COLS.len()).map(|i| col(i, COLS[i].0)));

        let order: Vec<usize> = if self.results_problems_first {
            problems_first(&rows)
        } else {
            (0..rows.len()).collect()
        };
        let body = order
            .into_iter()
            .enumerate()
            .map(|(pos, i)| self.render_result_row(pos, &rows[i], cx))
            .collect::<Vec<_>>();

        let table = div()
            .id("results-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_6()
            .py_4()
            .child(
                v_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(head)
                    .children(body),
            );

        v_flex()
            .id("process-results")
            .key_context(RESULTS_CONTEXT)
            .track_focus(&self.results_focus)
            .on_action(cx.listener(|this, _: &super::CloseResults, _, cx| this.close_results(cx)))
            .size_full()
            .child(header)
            .child(table)
            .into_any_element()
    }

    /// "12 files written · all on target" / "200 files written · 40 need attention":
    /// the outcome sits in the headline itself, coloured only where it reports a problem.
    fn render_headline(&self, counts: &ResultCounts, cx: &mut Context<Self>) -> Div {
        let t = cx.theme();
        let verdict = counts.verdict().map(|v| {
            let color = match v {
                Verdict::AllOnTarget { .. } => t.success,
                Verdict::AllAsRecorded => t.muted_foreground,
                Verdict::NeedAttention { failed: true, .. } => t.danger,
                Verdict::NeedAttention { failed: false, .. } => t.warning,
            };
            (v.text(), color)
        });
        let sep = t.muted_foreground;
        tabular(
            h_flex()
                .flex_wrap()
                .items_baseline()
                .gap_x_2()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(counts.headline())
        .children(verdict.map(|(text, color)| {
            h_flex()
                .gap_x_2()
                .child(div().text_color(sep).child("·"))
                .child(div().text_color(color).child(text))
        }))
    }

    fn render_result_row(&self, i: usize, r: &ResultRow, cx: &mut Context<Self>) -> AnyElement {
        let (icon, color, label) = status_parts(&r.status, cx);
        let t = cx.theme();
        let tint = match r.status {
            ResultStatus::OnTarget | ResultStatus::AsRecorded => None,
            ResultStatus::OffTarget | ResultStatus::Clipped => {
                Some(t.warning.opacity(theme::WARNING_ROW_ALPHA))
            }
            ResultStatus::Failed(_) => Some(t.danger.opacity(theme::DANGER_ROW_ALPHA)),
        };
        let bg = tint.unwrap_or(if i % 2 == 1 { t.table_even } else { t.table });
        let file: SharedString = r.file.clone().into();

        let deviation_cell: AnyElement = match r.deviation {
            Some(d) => h_flex()
                .gap_2()
                .items_center()
                .child(meter(d, color, cx))
                .child(tabular(div().flex_1().text_right().text_color(color)).child(deviation(d)))
                .into_any_element(),
            None => div()
                .text_color(t.muted_foreground)
                .child("—")
                .into_any_element(),
        };

        let line = h_flex()
            .items_center()
            .child(
                col(0, div().font_weight(FontWeight::MEDIUM).child(file.clone()))
                    .id(("result-file", i))
                    .tooltip(move |window, cx| Tooltip::new(file.clone()).build(window, cx)),
            )
            .child(col(1, r.length.clone()))
            .child(col(2, r.source.clone()).text_color(t.muted_foreground))
            .child(col(3, r.gain.clone()).text_color(t.muted_foreground))
            .child(
                col(4, r.measured.clone())
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(col(5, r.target.clone()))
            .child(col(6, deviation_cell))
            .child(col(
                7,
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .text_color(color)
                    .font_weight(FontWeight::MEDIUM)
                    .child(status_icon(icon, color))
                    .child(label),
            ));

        let reason = match &r.status {
            ResultStatus::Failed(reason) => Some(reason.clone()),
            ResultStatus::Clipped => Some(
                "Peak went over 0 dBFS after gain, so the file was clipped. Lower the target \
                 or use a 32-bit float source."
                    .into(),
            ),
            _ => None,
        };

        v_flex()
            .py_2()
            .gap_0p5()
            .text_sm()
            .bg(bg)
            .border_b_1()
            .border_color(t.table_row_border)
            .child(line)
            .children(reason.map(|text| div().px_2().text_xs().text_color(color).child(text)))
            .into_any_element()
    }
}
