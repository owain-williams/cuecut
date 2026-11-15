//! End-to-end: ProcessProject with the real WAV reader/writer and EBU R128 meter.

use application::{
    AssetOutcome, AudioBuffer, AudioReader, AudioWriter, LoudnessMeter, MarkerSource, PortError,
    ProcessError, ProcessProgress, ProcessProject, SampleFormat,
};
use domain::{AssetName, AssetPrefix, Lufs, Marker, Project, ProjectName, Seconds};
use infra_audio::{Ebur128Meter, WavReader, WavWriter};
use std::{f64::consts::PI, path::Path, sync::Arc};

struct FakeMarkers(Vec<f64>);
impl MarkerSource for FakeMarkers {
    fn read_markers(&self, _: &Path) -> Result<Vec<Marker>, PortError> {
        Ok(self
            .0
            .iter()
            .map(|t| Marker {
                position: Seconds::new(*t).unwrap(),
                label: String::new(),
            })
            .collect())
    }
}

/// 6 s stereo 48 kHz, 24-bit: three 2 s sections at different levels/frequencies.
fn source() -> AudioBuffer {
    let sr = 48_000u32;
    let sections = [(440.0, 0.05), (997.0, 0.5), (220.0, 0.2)];
    let mut samples = Vec::new();
    for (freq, amp) in sections {
        for i in 0..(2 * sr) {
            let v = (amp * (2.0 * PI * freq * i as f64 / sr as f64).sin()) as f32;
            samples.push(v);
            samples.push(v * 0.7);
        }
    }
    AudioBuffer {
        sample_rate: sr,
        channels: 2,
        format: SampleFormat::Int { bits: 24 },
        samples,
    }
}

#[test]
fn region_past_end_is_rejected_from_header_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("session.wav");
    WavWriter::new().write(&wav, &source()).unwrap();
    assert_eq!(WavReader::new().probe(&wav).unwrap().frames, 6 * 48_000);

    let out_dir = dir.path().join("out");
    let mut project = Project::new(
        ProjectName::new("P").unwrap(),
        AssetPrefix::new("VO").unwrap(),
        out_dir.clone(),
    );
    for name in ["a", "b"] {
        project
            .add_asset(AssetName::new(name).unwrap(), Lufs::new(-18.0).unwrap())
            .unwrap();
    }
    let uc = ProcessProject::new(
        Arc::new(FakeMarkers(vec![0.1, 1.9, 2.1, 7.0])),
        Arc::new(WavReader::new()),
        Arc::new(WavWriter::new()),
        Arc::new(Ebur128Meter::new()),
    );
    let err = uc
        .execute(&project, Path::new("unused.mid"), &wav, &mut |_| {})
        .unwrap_err();
    assert!(
        matches!(err, ProcessError::RegionBeyondAudio { index: 1, .. }),
        "{err:?}"
    );
    assert!(!out_dir.exists(), "nothing may be written");
}

#[test]
fn slices_are_written_at_target_loudness() {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("session.wav");
    WavWriter::new().write(&wav, &source()).unwrap();

    let out_dir = dir.path().join("out").join("nested");
    let mut project = Project::new(
        ProjectName::new("P").unwrap(),
        AssetPrefix::new("VO").unwrap(),
        out_dir.clone(),
    );
    let targets = [("quiet", -16.0), ("loud", -23.0), ("mid", -18.0)];
    for (name, t) in targets {
        project
            .add_asset(AssetName::new(name).unwrap(), Lufs::new(t).unwrap())
            .unwrap();
    }

    let uc = ProcessProject::new(
        Arc::new(FakeMarkers(vec![0.1, 1.9, 2.1, 3.9, 4.1, 5.9])),
        Arc::new(WavReader::new()),
        Arc::new(WavWriter::new()),
        Arc::new(Ebur128Meter::new()),
    );
    let mut events = Vec::new();
    let report = uc
        .execute(&project, Path::new("unused.mid"), &wav, &mut |e| {
            events.push(e)
        })
        .unwrap();
    assert_eq!(events[1], ProcessProgress::ReadingAudio);
    assert_eq!(report.failed(), 0, "{report:?}");

    let reader = WavReader::new();
    let meter = Ebur128Meter::new();
    for ((name, target), result) in targets.iter().zip(&report.results) {
        let AssetOutcome::Written {
            path,
            clipped,
            final_lufs,
            ..
        } = &result.outcome
        else {
            panic!("{result:?}")
        };
        assert!(!clipped);
        assert_eq!(path, &out_dir.join(format!("VO_{name}.wav")));
        let written = reader.read(path).unwrap();
        assert_eq!(written.format, SampleFormat::Int { bits: 24 });
        assert_eq!(written.channels, 2);
        let (start, end) = (
            (result.start_seconds * 48_000.0).round() as u64,
            (result.end_seconds * 48_000.0).round() as u64,
        );
        assert_eq!(written.frames(), end - start, "{name}: slice length");
        let lufs = meter.integrated_lufs(&written).unwrap();
        assert!((lufs - target).abs() < 0.1, "{name}: {lufs} vs {target}");
        // The reported loudness is the file's own, not the pre-write buffer's.
        assert_eq!(*final_lufs, lufs, "{name}: reported vs file");
    }
}
