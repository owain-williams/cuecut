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
