use crate::{
    audio::AudioInfo,
    error::{PortError, ProcessError},
    ports::{AudioReader, AudioWriter, LoudnessMeter},
};
use domain::{plan_slices, Decibels, MarkerSelection, Project, SliceJob};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessProgress {
    ReadingAudio,
    Asset {
        index: usize,
        total: usize,
        name: String,
    },
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssetOutcome {
    Written {
        path: PathBuf,
        measured_lufs: f64,
        gain_db: f64,
        /// Integrated loudness of the file as written, measured by reading it back from
        /// disk (so integer quantisation and clamping are included).
        final_lufs: f64,
        /// Sample peak after gain; > 1.0 means integer output was clipped.
        peak: f32,
        clipped: bool,
    },
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssetResult {
    pub asset_name: String,
    /// The loudness the slice was normalised to; `None` when normalisation was off for
    /// this asset and the slice was written as recorded (no gain).
    pub target_lufs: Option<f64>,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub outcome: AssetOutcome,
}

impl AssetResult {
    /// Measured minus target loudness in LU, for normalised, written files with a
    /// finite reading.
    pub fn deviation_lu(&self) -> Option<f64> {
        match (&self.outcome, self.target_lufs) {
            (AssetOutcome::Written { final_lufs, .. }, Some(target)) if final_lufs.is_finite() => {
                Some(final_lufs - target)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessReport {
    /// One entry per asset that was attempted, in asset order.
    pub results: Vec<AssetResult>,
    /// The user stopped the run; assets after the last result were not attempted.
    pub cancelled: bool,
    /// Assets the run would have produced had it not been cancelled.
    pub planned: usize,
}

impl ProcessReport {
    pub fn failed(&self) -> usize {
        self.results
            .iter()
            .filter(|r| matches!(r.outcome, AssetOutcome::Failed { .. }))
            .count()
    }
}

/// The "Process" use case: checked MIDI markers + WAV + project -> loudness-normalised
/// slices on disk.
///
/// Markers are loaded beforehand (through [`crate::MarkerSource`]) so the user can pick which
/// ones to slice; only the checked markers of the [`MarkerSelection`] become regions.
///
/// Structural problems (bad markers, count mismatch, regions past end of audio) abort
/// before anything is written. Per-asset problems (e.g. silent slice) are reported and
/// processing continues with the next asset.
///
/// Memory: the WAV is probed (header only) and then decoded one region at a time, so peak
/// memory is about the largest single slice, not the whole recording.
#[derive(Clone)]
pub struct ProcessProject {
    reader: Arc<dyn AudioReader>,
    writer: Arc<dyn AudioWriter>,
    meter: Arc<dyn LoudnessMeter>,
}

impl ProcessProject {
    pub fn new(
        reader: Arc<dyn AudioReader>,
        writer: Arc<dyn AudioWriter>,
        meter: Arc<dyn LoudnessMeter>,
    ) -> Self {
        Self {
            reader,
            writer,
            meter,
        }
    }

    /// Output paths this project would write that already exist on disk, in asset order.
    /// The UI asks the user before overwriting them.
    pub fn existing_outputs(&self, project: &Project) -> Vec<PathBuf> {
        project
            .assets()
            .iter()
            .map(|a| project.output_dir().join(project.output_file_name(a)))
            .filter(|p| self.writer.exists(p))
            .collect()
    }

    pub fn execute(
        &self,
        project: &Project,
        markers: &MarkerSelection,
        wav_path: &Path,
        progress: &mut dyn FnMut(ProcessProgress),
    ) -> Result<ProcessReport, ProcessError> {
        self.execute_cancellable(
            project,
            markers,
            wav_path,
            progress,
            &AtomicBool::new(false),
        )
    }

    /// Like [`Self::execute`], but checks `cancel` before each asset. Files already
    /// written stay on disk and are reported; the rest are not attempted.
    pub fn execute_cancellable(
        &self,
        project: &Project,
        markers: &MarkerSelection,
        wav_path: &Path,
        progress: &mut dyn FnMut(ProcessProgress),
        cancel: &AtomicBool,
    ) -> Result<ProcessReport, ProcessError> {
        let regions = markers.regions()?;
        let jobs = plan_slices(project, &regions)?;

        // Header only: the WAV is decoded one region at a time below.
        progress(ProcessProgress::ReadingAudio);
        let info = self.reader.probe(wav_path)?;
        let duration = info.duration_seconds();
        // Small tolerance: a region ending within one frame of EOF is fine.
        let tolerance = 1.0 / info.sample_rate.max(1) as f64;
        for (index, job) in jobs.iter().enumerate() {
            if job.region.end.value() > duration + tolerance {
                return Err(ProcessError::RegionBeyondAudio {
                    index,
                    start: job.region.start.value(),
                    end: job.region.end.value(),
                    duration,
                });
            }
        }

        let total = jobs.len();
        let mut results = Vec::with_capacity(total);
        let mut cancelled = false;
        for (index, job) in jobs.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            progress(ProcessProgress::Asset {
                index,
                total,
                name: job.asset.name.as_str().to_string(),
            });
            let outcome = match self.process_one(project, wav_path, &info, &job) {
                Ok(o) => o,
                Err(e) => AssetOutcome::Failed {
                    reason: e.to_string(),
                },
            };
            results.push(AssetResult {
                asset_name: job.asset.name.as_str().to_string(),
                target_lufs: job.asset.normalise.then(|| job.asset.target_lufs.value()),
                start_seconds: job.region.start.value(),
                end_seconds: job.region.end.value(),
                outcome,
            });
        }
        progress(ProcessProgress::Done);
        Ok(ProcessReport {
            results,
            cancelled,
            planned: total,
        })
    }

    fn process_one(
        &self,
        project: &Project,
        wav_path: &Path,
        info: &AudioInfo,
        job: &SliceJob,
    ) -> Result<AssetOutcome, ProcessError> {
        let sr = info.sample_rate;
        let mut slice = self.reader.read_frames(
            wav_path,
            job.region.start.to_frame(sr),
            job.region.end.to_frame(sr),
        )?;
        let measured = self.meter.integrated_lufs(&slice)?;
        // A silent (or too short to measure) slice almost always means misplaced markers,
        // so it fails whether or not it would be normalised.
        if !measured.is_finite() {
            return Err(domain::DomainError::SilentAudio.into());
        }
        // Normalisation off: the slice is written exactly as recorded.
        let gain = if job.asset.normalise {
            let gain = Decibels::to_reach(job.asset.target_lufs, measured)?;
            slice.apply_gain(gain.linear());
            gain
        } else {
            Decibels::new(0.0)
        };
        let peak = slice.peak();
        let clipped = !slice.format.is_float() && peak > 1.0;
        let path = project.output_dir().join(&job.file_name);
        self.writer
            .write(&path, &slice)
            .map_err(|e: PortError| ProcessError::Port(e))?;
        drop(slice);
        // Measure what actually landed on disk, not the in-memory buffer.
        let final_lufs = self
            .reader
            .read(&path)
            .and_then(|written| self.meter.integrated_lufs(&written))
            .map_err(|e| ProcessError::Verify {
                path: path.clone(),
                source: e,
            })?;
        Ok(AssetOutcome::Written {
            path,
            measured_lufs: measured,
            gain_db: gain.value(),
            final_lufs,
            peak,
            clipped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioBuffer, SampleFormat};
    use domain::{AssetName, AssetPrefix, Lufs, Marker, ProjectName, Seconds};
    use std::sync::Mutex;

    fn markers(times: &[f64]) -> MarkerSelection {
        MarkerSelection::all_checked(
            times
                .iter()
                .map(|t| Marker {
                    position: Seconds::new(*t).unwrap(),
                    label: String::new(),
                })
                .collect(),
        )
    }
    /// In-memory "disk": the source recording at `w`, plus every file written so far.
    /// Records every `read_frames` range asked of the source.
    #[derive(Default)]
    struct FakeDisk {
        source: Option<AudioBuffer>,
        files: Mutex<Vec<(PathBuf, AudioBuffer)>>,
        reads: Mutex<Vec<(u64, u64)>>,
        /// Store every written sample at half amplitude (-6.02 dB), so a measurement of
        /// the file differs from one of the buffer handed to `write`.
        lossy: bool,
    }
    impl FakeDisk {
        fn file(&self, p: &Path) -> Result<AudioBuffer, PortError> {
            if p == Path::new("w") {
                return self.source.clone().ok_or(PortError::NotFound("w".into()));
            }
            self.files
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|(path, _)| path == p)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| PortError::NotFound(p.display().to_string()))
        }
    }
    impl AudioReader for FakeDisk {
        fn probe(&self, p: &Path) -> Result<AudioInfo, PortError> {
            let audio = self.file(p)?;
            Ok(AudioInfo {
                sample_rate: audio.sample_rate,
                channels: audio.channels,
                format: audio.format,
                frames: audio.frames(),
            })
        }
        fn read_frames(&self, p: &Path, start: u64, end: u64) -> Result<AudioBuffer, PortError> {
            if p == Path::new("w") {
                self.reads.lock().unwrap().push((start, end));
            }
            Ok(self.file(p)?.slice_frames(start, end))
        }
    }
    impl AudioWriter for FakeDisk {
        fn write(&self, p: &Path, b: &AudioBuffer) -> Result<(), PortError> {
            let mut b = b.clone();
            if self.lossy {
                b.samples.iter_mut().for_each(|s| *s *= 0.5);
            }
            self.files.lock().unwrap().push((p.to_path_buf(), b));
            Ok(())
        }
    }
    /// Fake meter: "LUFS" = 20*log10(peak); silence -> -inf. Gain math is still log-linear.
    struct PeakMeter;
    impl LoudnessMeter for PeakMeter {
        fn integrated_lufs(&self, b: &AudioBuffer) -> Result<f64, PortError> {
            let p = b.peak();
            Ok(if p == 0.0 {
                f64::NEG_INFINITY
            } else {
                20.0 * (p as f64).log10()
            })
        }
    }

    struct Setup {
        uc: ProcessProject,
        markers: MarkerSelection,
        disk: Arc<FakeDisk>,
        project: Project,
    }

    fn setup(times: Vec<f64>, assets: &[&str]) -> Setup {
        // 1 s @ 10 Hz mono: first half 0.1 amplitude, second half silent.
        let mut samples = vec![0.1f32; 5];
        samples.extend(vec![0.0f32; 5]);
        let audio = AudioBuffer {
            sample_rate: 10,
            channels: 1,
            format: SampleFormat::Int { bits: 16 },
            samples,
        };
        let disk = Arc::new(FakeDisk {
            source: Some(audio),
            ..Default::default()
        });
        let uc = ProcessProject::new(disk.clone(), disk.clone(), Arc::new(PeakMeter));
        let mut p = Project::new(
            ProjectName::new("P").unwrap(),
            AssetPrefix::new("VO").unwrap(),
            "/out".into(),
        );
        for a in assets {
            p.add_asset(AssetName::new(a).unwrap(), Lufs::new(-6.0).unwrap())
                .unwrap();
        }
        Setup {
            uc,
            markers: markers(&times),
            disk,
            project: p,
        }
    }

    #[test]
    fn slices_and_normalises() {
        let Setup {
            uc,
            markers: m,
            disk,
            project: p,
        } = setup(vec![0.0, 0.5, 0.5, 1.0], &["a", "b"]);
        let mut events = vec![];
        let r = uc
            .execute(&p, &m, Path::new("w"), &mut |e| events.push(e))
            .unwrap();
        let written = disk.files.lock().unwrap();
        assert_eq!(written.len(), 1, "silent second slice must not be written");
        assert_eq!(written[0].0, PathBuf::from("/out/VO_a.wav"));
        assert_eq!(written[0].1.frames(), 5);
        match &r.results[0].outcome {
            AssetOutcome::Written {
                final_lufs,
                gain_db,
                ..
            } => {
                assert!((final_lufs + 6.0).abs() < 1e-4);
                assert!((gain_db - 14.0).abs() < 1e-4);
            }
            o => panic!("{o:?}"),
        }
        assert!(matches!(r.results[1].outcome, AssetOutcome::Failed { .. }));
        assert_eq!(r.failed(), 1);
        assert_eq!(events.last(), Some(&ProcessProgress::Done));
        assert_eq!(events[0], ProcessProgress::ReadingAudio);
        // Only each region is decoded, never the whole file.
        assert_eq!(*disk.reads.lock().unwrap(), vec![(0, 5), (5, 10)]);
        assert_eq!(
            r.results[0].deviation_lu().map(|d| d.abs() < 1e-4),
            Some(true)
        );
        assert_eq!(r.results[1].deviation_lu(), None);
    }

    #[test]
    fn normalisation_off_writes_the_slice_as_recorded() {
        let Setup {
            uc,
            markers: m,
            disk,
            project: mut p,
        } = setup(vec![0.0, 0.5, 0.5, 1.0], &["a", "b"]);
        p.set_all_normalise(false);
        let r = uc.execute(&p, &m, Path::new("w"), &mut |_| {}).unwrap();
        let written = disk.files.lock().unwrap();
        // A silent slice still fails: it points at misplaced markers.
        assert_eq!(written.len(), 1, "silent second slice must not be written");
        assert_eq!(written[0].1.samples, vec![0.1f32; 5], "no gain applied");
        let AssetOutcome::Written {
            gain_db,
            final_lufs,
            clipped,
            ..
        } = r.results[0].outcome
        else {
            panic!("{:?}", r.results[0]);
        };
        assert_eq!(gain_db, 0.0);
        assert!((final_lufs - 20.0 * 0.1f64.log10()).abs() < 1e-4);
        assert!(!clipped);
        assert_eq!(r.results[0].target_lufs, None);
        assert_eq!(r.results[0].deviation_lu(), None);
        assert!(matches!(r.results[1].outcome, AssetOutcome::Failed { .. }));
        assert_eq!(r.failed(), 1);
    }

    #[test]
    fn normalisation_is_per_asset() {
        let Setup {
            uc,
            markers: m,
            disk,
            project: mut p,
        } = setup(vec![0.0, 0.2, 0.2, 0.4], &["a", "b"]);
        let b = p.assets()[1].id;
        p.set_asset_normalise(b, false).unwrap();
        let r = uc.execute(&p, &m, Path::new("w"), &mut |_| {}).unwrap();
        assert_eq!(r.results[0].target_lufs, Some(-6.0));
        assert_eq!(r.results[1].target_lufs, None);
        let written = disk.files.lock().unwrap();
        assert!(
            (written[0].1.peak() - 0.501_187).abs() < 1e-4,
            "a reaches -6"
        );
        assert_eq!(written[1].1.peak(), 0.1, "b is untouched");
    }

    #[test]
    fn slices_only_checked_markers() {
        let Setup {
            uc,
            mut markers,
            disk,
            project,
        } = setup(vec![0.0, 0.2, 0.3, 0.5], &["a"]);
        // Skip the 0.2 / 0.3 markers: one region 0.0–0.5.
        markers.check_only([0, 3]);
        let r = uc
            .execute(&project, &markers, Path::new("w"), &mut |_| {})
            .unwrap();
        assert_eq!(r.results.len(), 1);
        assert_eq!(
            (r.results[0].start_seconds, r.results[0].end_seconds),
            (0.0, 0.5)
        );
        assert_eq!(*disk.reads.lock().unwrap(), vec![(0, 5)]);
        // An odd checked count aborts before anything is read.
        markers.check_only([0]);
        assert!(matches!(
            uc.execute(&project, &markers, Path::new("w"), &mut |_| {}),
            Err(ProcessError::Domain(domain::DomainError::OddMarkerCount(1)))
        ));
    }

    #[test]
    fn final_loudness_is_measured_from_the_written_file() {
        let Setup {
            uc,
            markers: m,
            disk,
            project,
        } = setup(vec![0.0, 0.5], &["a"]);
        // Same use case, but a disk that loses 6 dB on write.
        let lossy = Arc::new(FakeDisk {
            source: disk.source.clone(),
            lossy: true,
            ..Default::default()
        });
        let uc = ProcessProject::new(lossy.clone(), lossy, uc.meter.clone());
        let r = uc
            .execute(&project, &m, Path::new("w"), &mut |_| {})
            .unwrap();
        let AssetOutcome::Written { final_lufs, .. } = r.results[0].outcome else {
            panic!("{:?}", r.results[0]);
        };
        let half = 20.0 * 0.5f64.log10();
        assert!((final_lufs - (-6.0 + half)).abs() < 1e-4, "{final_lufs}");
        assert!((r.results[0].deviation_lu().unwrap() - half).abs() < 1e-4);
    }

    #[test]
    fn unreadable_output_is_reported_per_asset() {
        struct WriteOnly(Arc<FakeDisk>);
        impl AudioReader for WriteOnly {
            fn probe(&self, p: &Path) -> Result<AudioInfo, PortError> {
                self.0.probe(p)
            }
            fn read_frames(&self, p: &Path, s: u64, e: u64) -> Result<AudioBuffer, PortError> {
                match p == Path::new("w") {
                    true => self.0.read_frames(p, s, e),
                    false => Err(PortError::Other("locked".into())),
                }
            }
        }
        let Setup {
            uc,
            markers: m,
            disk,
            project,
        } = setup(vec![0.0, 0.5], &["a"]);
        let uc = ProcessProject::new(
            Arc::new(WriteOnly(disk.clone())),
            disk.clone(),
            uc.meter.clone(),
        );
        let r = uc
            .execute(&project, &m, Path::new("w"), &mut |_| {})
            .unwrap();
        let AssetOutcome::Failed { reason } = &r.results[0].outcome else {
            panic!("{:?}", r.results[0]);
        };
        assert!(
            reason.starts_with("Written, but the file could not be read back"),
            "{reason}"
        );
        assert_eq!(disk.files.lock().unwrap().len(), 1);
    }

    #[test]
    fn aborts_on_count_mismatch_before_writing() {
        let Setup {
            uc,
            markers: m,
            disk,
            project: p,
        } = setup(vec![0.0, 0.5], &["a", "b"]);
        assert!(uc.execute(&p, &m, Path::new("w"), &mut |_| {}).is_err());
        assert!(disk.files.lock().unwrap().is_empty());
    }

    #[test]
    fn aborts_when_region_past_end() {
        let Setup {
            uc,
            markers: m,
            disk,
            project: p,
        } = setup(vec![0.0, 0.5, 0.5, 2.0], &["a", "b"]);
        assert!(matches!(
            uc.execute(&p, &m, Path::new("w"), &mut |_| {}),
            Err(ProcessError::RegionBeyondAudio { index: 1, .. })
        ));
        // Validation uses the probed duration, before any audio is decoded or written.
        assert!(disk.reads.lock().unwrap().is_empty());
        assert!(disk.files.lock().unwrap().is_empty());
    }

    #[test]
    fn cancel_stops_before_the_next_asset_and_keeps_written_results() {
        let Setup {
            uc,
            project,
            markers,
            ..
        } = setup(vec![0.0, 0.4, 0.5, 0.9], &["a", "b"]);
        let cancel = AtomicBool::new(false);
        let report = uc
            .execute_cancellable(
                &project,
                &markers,
                Path::new("w"),
                &mut |e| {
                    if let ProcessProgress::Asset { index: 0, .. } = e {
                        cancel.store(true, Ordering::Relaxed);
                    }
                },
                &cancel,
            )
            .unwrap();
        assert!(report.cancelled);
        assert_eq!(report.planned, 2);
        assert_eq!(report.results.len(), 1);
    }
}
