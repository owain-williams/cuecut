//! Process run status and report rows.
use application::{AssetOutcome, ProcessProgress, ProcessReport};

use super::format;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum RunStatus {
    #[default]
    Idle,
    Running(Option<ProcessProgress>),
    /// The run completed (individual assets may still have failed).
    Finished(ProcessReport),
    /// The run aborted before writing anything (bad markers, count mismatch, ...).
    Aborted(String),
}

impl RunStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, RunStatus::Running(_))
    }

    pub fn progress_text(&self) -> Option<String> {
        let RunStatus::Running(p) = self else {
            return None;
        };
        Some(match p {
            None => "Starting…".into(),
            Some(ProcessProgress::ReadingAudio) => "Reading WAV…".into(),
            Some(ProcessProgress::Asset { index, total, name }) => {
                format!("Processing {} of {total}: {name}", index + 1)
            }
            Some(ProcessProgress::Done) => "Finishing…".into(),
        })
    }

    /// 0.0..=1.0 for a progress bar.
    pub fn fraction(&self) -> f32 {
        match self {
            RunStatus::Running(Some(ProcessProgress::Asset { index, total, .. })) if *total > 0 => {
                *index as f32 / *total as f32
            }
            RunStatus::Running(Some(ProcessProgress::Done)) | RunStatus::Finished(_) => 1.0,
            _ => 0.0,
        }
    }
}

/// A written file within this many LU of its target counts as on target.
pub const ON_TARGET_TOLERANCE_LU: f64 = 0.5;

/// How one asset came out, in order of severity for display.
#[derive(Debug, Clone, PartialEq)]
pub enum ResultStatus {
    OnTarget,
    /// Written, but the file measures further than the tolerance from its target.
    OffTarget,
    /// Written, but integer output clipped (peak > 0 dBFS after gain).
    Clipped,
    Failed(String),
    /// Written without gain because normalisation was off for this asset.
    AsRecorded,
}

/// One line of the results screen; every text cell is display-ready.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultRow {
    /// Output file name, or the asset name when nothing was written.
    pub file: String,
    pub length: String,
    /// Loudness of the slice before gain.
    pub source: String,
    pub gain: String,
    /// Loudness measured from the written file.
    pub measured: String,
    pub target: String,
    /// Measured minus target, in LU.
    pub deviation: Option<f64>,
    pub status: ResultStatus,
}

pub fn result_rows(report: &ProcessReport) -> Vec<ResultRow> {
    report
        .results
        .iter()
        .map(|r| {
            let base = ResultRow {
                file: r.asset_name.clone(),
                length: format::seconds(r.end_seconds - r.start_seconds),
                source: "—".into(),
                gain: "—".into(),
                measured: "—".into(),
                target: r.target_lufs.map_or("Off".into(), format::lufs),
                deviation: r.deviation_lu(),
                status: ResultStatus::OnTarget,
            };
            match &r.outcome {
                AssetOutcome::Written {
                    path,
                    measured_lufs,
                    gain_db,
                    final_lufs,
                    clipped,
                    ..
                } => {
                    let off = base
                        .deviation
                        .is_none_or(|d| d.abs() > ON_TARGET_TOLERANCE_LU);
                    let as_recorded = r.target_lufs.is_none();
                    ResultRow {
                        file: path
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or(base.file.clone()),
                        source: format::lufs(*measured_lufs),
                        gain: if as_recorded {
                            "—".into()
                        } else {
                            format::db(*gain_db)
                        },
                        measured: format::lufs(*final_lufs),
                        status: match (clipped, off) {
                            _ if as_recorded => ResultStatus::AsRecorded,
                            (true, _) => ResultStatus::Clipped,
                            (false, true) => ResultStatus::OffTarget,
                            (false, false) => ResultStatus::OnTarget,
                        },
                        ..base
                    }
                }
                AssetOutcome::Failed { reason } => ResultRow {
                    status: ResultStatus::Failed(reason.clone()),
                    ..base
                },
            }
        })
        .collect()
}

/// Counts behind the results headline.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResultCounts {
    /// Assets attempted (one row each).
    pub total: usize,
    pub on_target: usize,
    pub off_target: usize,
    pub clipped: usize,
    pub failed: usize,
    /// Written without gain (normalisation off). Never a problem.
    pub as_recorded: usize,
    /// Assets the run would have produced; more than `total` when it was cancelled.
    pub planned: usize,
    pub cancelled: bool,
}

/// What the results headline says after the file count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every attempted file was written, and every normalised one is on target.
    /// `as_recorded` files were written without gain and have no target to meet.
    AllOnTarget { as_recorded: usize },
    /// Every file was written without gain: there is no target to report against.
    AllAsRecorded,
    /// Files that are off target, clipped or failed. `failed` is true when any failed.
    NeedAttention { count: usize, failed: bool },
}

impl ResultCounts {
    /// Counts for a finished run, including whether it was cancelled.
    pub fn of_report(report: &ProcessReport, rows: &[ResultRow]) -> Self {
        Self {
            planned: report.planned.max(rows.len()),
            cancelled: report.cancelled,
            ..Self::of(rows)
        }
    }

    pub fn of(rows: &[ResultRow]) -> Self {
        rows.iter().fold(
            Self {
                total: rows.len(),
                planned: rows.len(),
                ..Self::default()
            },
            |mut c, r| {
                match r.status {
                    ResultStatus::OnTarget => c.on_target += 1,
                    ResultStatus::OffTarget => c.off_target += 1,
                    ResultStatus::Clipped => c.clipped += 1,
                    ResultStatus::Failed(_) => c.failed += 1,
                    ResultStatus::AsRecorded => c.as_recorded += 1,
                }
                c
            },
        )
    }

    pub fn written(&self) -> usize {
        self.total - self.failed
    }

    /// Files needing a second look: off target, clipped or failed.
    pub fn problems(&self) -> usize {
        self.off_target + self.clipped + self.failed
    }

    /// "12 files written", "11 of 12 files written", "No files written",
    /// "Cancelled: 5 of 12 files written".
    pub fn headline(&self) -> String {
        let plural = |n: usize| if n == 1 { "file" } else { "files" };
        let written = self.written();
        if self.cancelled {
            return format!(
                "Cancelled: {written} of {} {} written",
                self.planned,
                plural(self.planned)
            );
        }
        match (written, self.failed) {
            (0, _) => "No files written".into(),
            (w, 0) => format!("{w} {} written", plural(w)),
            (w, _) => format!("{w} of {} {} written", self.total, plural(self.total)),
        }
    }

    /// The outcome after the count, so the headline never reads as success while
    /// files are off target. `None` when nothing was attempted.
    pub fn verdict(&self) -> Option<Verdict> {
        match (self.total, self.problems()) {
            (0, _) => None,
            (t, 0) if self.as_recorded == t => Some(Verdict::AllAsRecorded),
            (_, 0) => Some(Verdict::AllOnTarget {
                as_recorded: self.as_recorded,
            }),
            (_, count) => Some(Verdict::NeedAttention {
                count,
                failed: self.failed > 0,
            }),
        }
    }

    /// One line for the editor once the results screen is closed.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{} written", self.written())];
        if self.cancelled {
            parts.push(format!(
                "cancelled after {} of {}",
                self.total, self.planned
            ));
        }
        match self.verdict() {
            Some(Verdict::AllOnTarget { as_recorded: 0 }) => parts.push("all on target".into()),
            Some(Verdict::AllOnTarget { .. }) => parts.push("normalised files on target".into()),
            _ => {}
        }
        if self.problems() > 0 {
            for (n, label) in [
                (self.off_target, "off target"),
                (self.clipped, "clipped"),
                (self.failed, "failed"),
            ] {
                if n > 0 {
                    parts.push(format!("{n} {label}"));
                }
            }
        }
        if self.as_recorded > 0 {
            parts.push(format!("{} as recorded", self.as_recorded));
        }
        parts.join(" · ")
    }
}

impl Verdict {
    pub fn text(&self) -> String {
        match self {
            Verdict::AllOnTarget { as_recorded: 0 } => "all on target".into(),
            Verdict::AllOnTarget { .. } => "normalised files on target".into(),
            Verdict::AllAsRecorded => "written as recorded".into(),
            Verdict::NeedAttention { count: 1, .. } => "1 needs attention".into(),
            Verdict::NeedAttention { count, .. } => format!("{count} need attention"),
        }
    }
}

/// Display order for result rows: worst first (failed, clipped, off target, on
/// target), keeping asset order within each status. Returns indexes into `rows`.
pub fn problems_first(rows: &[ResultRow]) -> Vec<usize> {
    let rank = |s: &ResultStatus| match s {
        ResultStatus::Failed(_) => 0,
        ResultStatus::Clipped => 1,
        ResultStatus::OffTarget => 2,
        ResultStatus::OnTarget | ResultStatus::AsRecorded => 3,
    };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&i| rank(&rows[i].status));
    order
}

/// `+0.1 LU`. Deviation is shown to one decimal like every other loudness figure.
pub fn deviation(lu: f64) -> String {
    // Avoid "-0.0" for tiny negative deviations.
    let v = (lu * 10.0).round() / 10.0;
    format!("{:+.1} LU", if v == 0.0 { 0.0 } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::AssetResult;
    use std::path::PathBuf;

    fn report() -> ProcessReport {
        ProcessReport {
            results: vec![
                AssetResult {
                    asset_name: "a".into(),
                    target_lufs: Some(-16.0),
                    start_seconds: 0.0,
                    end_seconds: 1.0,
                    outcome: AssetOutcome::Written {
                        path: PathBuf::from("a.wav"),
                        measured_lufs: -20.0,
                        gain_db: 4.0,
                        final_lufs: -16.0,
                        peak: 1.2,
                        clipped: true,
                    },
                },
                AssetResult {
                    asset_name: "b".into(),
                    target_lufs: Some(-16.0),
                    start_seconds: 1.0,
                    end_seconds: 2.0,
                    outcome: AssetOutcome::Failed {
                        reason: "silent".into(),
                    },
                },
            ],
            cancelled: false,
            planned: 2,
        }
    }

    #[test]
    fn rows_counts_and_copy() {
        let rows = result_rows(&report());
        assert_eq!(rows[0].file, "a.wav");
        assert_eq!(rows[0].gain, "+4.00");
        assert_eq!(rows[0].status, ResultStatus::Clipped);
        assert_eq!(rows[1].file, "b");
        assert_eq!(rows[1].status, ResultStatus::Failed("silent".into()));
        assert_eq!(rows[1].measured, "—");
        assert_eq!(rows[1].deviation, None);
        let c = ResultCounts::of(&rows);
        assert_eq!(c.headline(), "1 of 2 files written");
        assert_eq!(
            c.verdict(),
            Some(Verdict::NeedAttention {
                count: 2,
                failed: true
            })
        );
        assert_eq!(c.verdict().unwrap().text(), "2 need attention");
        assert_eq!(c.summary(), "1 written · 1 clipped · 1 failed");
        assert_eq!(problems_first(&rows), vec![1, 0]);
    }

    #[test]
    fn off_target_uses_tolerance() {
        let mut r = report();
        r.results.truncate(1);
        let AssetOutcome::Written {
            clipped,
            final_lufs,
            ..
        } = &mut r.results[0].outcome
        else {
            unreachable!()
        };
        *clipped = false;
        *final_lufs = -16.4;
        assert_eq!(result_rows(&r)[0].status, ResultStatus::OnTarget);
        let AssetOutcome::Written { final_lufs, .. } = &mut r.results[0].outcome else {
            unreachable!()
        };
        *final_lufs = -16.6;
        let rows = result_rows(&r);
        assert_eq!(rows[0].status, ResultStatus::OffTarget);
        assert_eq!(ResultCounts::of(&rows).headline(), "1 file written");
        assert_eq!(
            ResultCounts::of(&rows).verdict().unwrap().text(),
            "1 needs attention"
        );
    }

    #[test]
    fn cancelled_run_headline() {
        let mut r = report();
        r.cancelled = true;
        r.planned = 5;
        let rows = result_rows(&r);
        let c = ResultCounts::of_report(&r, &rows);
        assert_eq!(c.headline(), "Cancelled: 1 of 5 files written");
        assert_eq!(
            c.summary(),
            "1 written · cancelled after 2 of 5 · 1 clipped · 1 failed"
        );
    }

    #[test]
    fn normalisation_off_is_as_recorded_not_off_target() {
        let mut r = report();
        r.results.truncate(1);
        r.results[0].target_lufs = None;
        let AssetOutcome::Written { clipped, .. } = &mut r.results[0].outcome else {
            unreachable!()
        };
        *clipped = false;
        let rows = result_rows(&r);
        assert_eq!(rows[0].status, ResultStatus::AsRecorded);
        assert_eq!(rows[0].target, "Off");
        assert_eq!(rows[0].gain, "—");
        assert_eq!(rows[0].deviation, None);
        let c = ResultCounts::of(&rows);
        assert_eq!(c.problems(), 0);
        assert_eq!(c.verdict(), Some(Verdict::AllAsRecorded));
        assert_eq!(c.summary(), "1 written · 1 as recorded");

        // Mixed with a normalised file on target.
        let mut on = r.results[0].clone();
        on.target_lufs = Some(-16.0);
        r.results.push(on);
        let rows = result_rows(&r);
        assert_eq!(rows[1].status, ResultStatus::OnTarget);
        let c = ResultCounts::of(&rows);
        assert_eq!(c.verdict(), Some(Verdict::AllOnTarget { as_recorded: 1 }));
        assert_eq!(c.verdict().unwrap().text(), "normalised files on target");
        assert_eq!(
            c.summary(),
            "2 written · normalised files on target · 1 as recorded"
        );

        // Mixed with a problem: the problem wins the verdict, as recorded is still listed.
        let mut off = r.results[1].clone();
        let AssetOutcome::Written { final_lufs, .. } = &mut off.outcome else {
            unreachable!()
        };
        *final_lufs = -18.0;
        r.results.push(off);
        let c = ResultCounts::of(&result_rows(&r));
        assert_eq!(
            c.verdict(),
            Some(Verdict::NeedAttention {
                count: 1,
                failed: false
            })
        );
        assert_eq!(c.summary(), "3 written · 1 off target · 1 as recorded");
    }

    #[test]
    fn deviation_text() {
        assert_eq!(deviation(0.04), "+0.0 LU");
        assert_eq!(deviation(-0.04), "+0.0 LU");
        assert_eq!(deviation(-0.76), "-0.8 LU");
        assert_eq!(deviation(1.25), "+1.3 LU");
    }

    #[test]
    fn progress() {
        let s = RunStatus::Running(Some(ProcessProgress::Asset {
            index: 1,
            total: 4,
            name: "x".into(),
        }));
        assert_eq!(s.progress_text().unwrap(), "Processing 2 of 4: x");
        assert_eq!(s.fraction(), 0.25);
        assert!(RunStatus::Idle.progress_text().is_none());
    }
}

/// Most file names listed in the overwrite warning before "and N more".
pub const OVERWRITE_LIST_MAX: usize = 5;

/// Title and detail for the "files will be replaced" confirmation.
pub fn overwrite_warning(
    existing: &[std::path::PathBuf],
    folder: &std::path::Path,
) -> (String, String) {
    let n = existing.len();
    let title = format!(
        "{n} file{} already exist{} in \"{}\" and will be replaced",
        if n == 1 { "" } else { "s" },
        if n == 1 { "s" } else { "" },
        folder.display()
    );
    let mut lines: Vec<String> = existing
        .iter()
        .take(OVERWRITE_LIST_MAX)
        .map(|p| {
            p.file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string())
        })
        .map(|name| format!("• {name}"))
        .collect();
    if n > OVERWRITE_LIST_MAX {
        lines.push(format!("…and {} more", n - OVERWRITE_LIST_MAX));
    }
    (title, lines.join("\n"))
}

#[cfg(test)]
mod overwrite_tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn lists_up_to_five_names() {
        let files: Vec<PathBuf> = (1..=7)
            .map(|i| PathBuf::from(format!("/o/a{i}.wav")))
            .collect();
        let (title, detail) = overwrite_warning(&files, Path::new("/o"));
        assert_eq!(
            title,
            "7 files already exist in \"/o\" and will be replaced"
        );
        assert_eq!(detail.lines().count(), 6);
        assert!(detail.starts_with("• a1.wav"));
        assert!(detail.ends_with("…and 2 more"));

        let (title, detail) = overwrite_warning(&files[..1], Path::new("/o"));
        assert_eq!(
            title,
            "1 file already exists in \"/o\" and will be replaced"
        );
        assert_eq!(detail, "• a1.wav");
    }
}
