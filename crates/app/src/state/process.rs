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
            Some(ProcessProgress::ReadingMarkers) => "Reading MIDI markers…".into(),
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

/// One rendered line of the report table; every cell is display-ready.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportRow {
    pub asset: String,
    pub in_s: String,
    pub out_s: String,
    pub target: String,
    pub measured: String,
    pub gain: String,
    pub final_lufs: String,
    pub clipped: bool,
    pub failure: Option<String>,
}

pub fn report_rows(report: &ProcessReport) -> Vec<ReportRow> {
    report
        .results
        .iter()
        .map(|r| {
            let base = ReportRow {
                asset: r.asset_name.clone(),
                in_s: format::seconds(r.start_seconds),
                out_s: format::seconds(r.end_seconds),
                target: format::lufs(r.target_lufs),
                measured: "—".into(),
                gain: "—".into(),
                final_lufs: "—".into(),
                clipped: false,
                failure: None,
            };
            match &r.outcome {
                AssetOutcome::Written {
                    measured_lufs,
                    gain_db,
                    final_lufs,
                    clipped,
                    ..
                } => ReportRow {
                    measured: format::lufs(*measured_lufs),
                    gain: format::db(*gain_db),
                    final_lufs: format::lufs(*final_lufs),
                    clipped: *clipped,
                    ..base
                },
                AssetOutcome::Failed { reason } => ReportRow {
                    failure: Some(reason.clone()),
                    ..base
                },
            }
        })
        .collect()
}

pub fn report_summary(report: &ProcessReport) -> String {
    let failed = report.failed();
    let clipped = report
        .results
        .iter()
        .filter(|r| matches!(r.outcome, AssetOutcome::Written { clipped: true, .. }))
        .count();
    let written = report.results.len() - failed;
    let mut s = format!("{written} written, {failed} failed");
    if clipped > 0 {
        s.push_str(&format!(", {clipped} clipped"));
    }
    s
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
                    target_lufs: -16.0,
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
                    target_lufs: -16.0,
                    start_seconds: 1.0,
                    end_seconds: 2.0,
                    outcome: AssetOutcome::Failed {
                        reason: "silent".into(),
                    },
                },
            ],
        }
    }

    #[test]
    fn rows_and_summary() {
        let rows = report_rows(&report());
        assert_eq!(rows[0].gain, "+4.00");
        assert!(rows[0].clipped);
        assert_eq!(rows[1].failure.as_deref(), Some("silent"));
        assert_eq!(rows[1].measured, "—");
        assert_eq!(report_summary(&report()), "1 written, 1 failed, 1 clipped");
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
