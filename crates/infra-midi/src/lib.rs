//! MIDI marker adapter: reads Standard MIDI Files (format 0 and 1) with `midly`
//! and resolves marker tick positions to absolute seconds through the tempo map.
//!
//! * Marker meta events (FF 06) are collected from every track. Cue points
//!   (FF 07) are used instead only when the file has no markers at all.
//! * The tempo map merges Tempo events (FF 51) from every track; before the
//!   first one the SMF default of 500 000 µs per quarter note (120 BPM) applies.
//! * SMPTE timecode timing is supported; tempo does not affect seconds there.
use application::{MarkerSource, PortError};
use domain::{Marker, Seconds};
use midly::{Fps, MetaMessage, Smf, Timing, TrackEventKind};
use std::path::Path;

/// SMF default tempo before the first Tempo event: 120 BPM.
const DEFAULT_US_PER_QUARTER: u32 = 500_000;

#[derive(Debug, Default, Clone)]
pub struct MidiMarkerSource;

impl MidiMarkerSource {
    pub fn new() -> Self {
        Self
    }

    /// Read markers, tempo changes and time signatures from a MIDI file.
    ///
    /// All lists are sorted by tick (stable, so file order is kept for events
    /// at the same tick; across tracks, lower track index comes first).
    pub fn read_timeline(midi_path: &Path) -> Result<MidiTimeline, PortError> {
        let path_str = midi_path.display().to_string();
        let bytes = std::fs::read(midi_path).map_err(|e| PortError::Io {
            path: path_str.clone(),
            message: e.to_string(),
        })?;
        parse_timeline(&bytes).map_err(|message| PortError::InvalidFormat {
            path: path_str,
            message,
        })
    }
}

impl MarkerSource for MidiMarkerSource {
    /// Returns markers sorted by time (stable for identical times).
    fn read_markers(&self, midi_path: &Path) -> Result<Vec<Marker>, PortError> {
        let path_str = midi_path.display().to_string();
        let timeline = Self::read_timeline(midi_path)?;
        timeline
            .markers
            .into_iter()
            .map(|m| {
                Seconds::new(m.seconds)
                    .map(|position| Marker {
                        position,
                        label: m.label,
                    })
                    .map_err(|e| PortError::InvalidFormat {
                        path: path_str.clone(),
                        message: format!("marker time out of range: {e}"),
                    })
            })
            .collect()
    }
}

/// Everything time-related in a MIDI file, as plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiTimeline {
    /// Ticks per quarter note for metrical files, `None` for SMPTE timing.
    pub ticks_per_quarter: Option<u16>,
    /// Marker events (or cue points when the file contains no markers).
    pub markers: Vec<TimelineMarker>,
    /// Which meta event kind `markers` came from.
    pub marker_kind: MarkerKind,
    pub tempo_changes: Vec<TempoChange>,
    pub time_signatures: Vec<TimeSignature>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    /// FF 06 marker events.
    Marker,
    /// FF 07 cue points (fallback when the file has no markers).
    CuePoint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineMarker {
    pub tick: u64,
    pub seconds: f64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoChange {
    pub tick: u64,
    pub seconds: f64,
    pub micros_per_quarter: u32,
}

impl TempoChange {
    pub fn bpm(&self) -> f64 {
        60_000_000.0 / self.micros_per_quarter as f64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignature {
    pub tick: u64,
    pub seconds: f64,
    pub numerator: u8,
    /// Actual denominator (e.g. 4 for x/4), not the SMF power-of-two exponent.
    pub denominator: u32,
    /// MIDI clocks per metronome click.
    pub clocks_per_click: u8,
    /// Notated 32nd notes per MIDI quarter note.
    pub thirty_seconds_per_quarter: u8,
}

/// Raw events gathered in a first pass, before tick -> seconds conversion.
struct RawEvents {
    markers: Vec<(u64, String)>,
    cues: Vec<(u64, String)>,
    tempos: Vec<(u64, u32)>,
    time_sigs: Vec<(u64, u8, u8, u8, u8)>,
}

fn decode_label(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_matches(|c: char| c.is_whitespace() || c == '\0')
        .to_string()
}

fn collect_events(smf: &Smf) -> RawEvents {
    let mut raw = RawEvents {
        markers: vec![],
        cues: vec![],
        tempos: vec![],
        time_sigs: vec![],
    };
    for track in &smf.tracks {
        let mut tick: u64 = 0;
        for event in track {
            tick += u64::from(event.delta.as_int());
            if let TrackEventKind::Meta(meta) = event.kind {
                match meta {
                    MetaMessage::Marker(b) => raw.markers.push((tick, decode_label(b))),
                    MetaMessage::CuePoint(b) => raw.cues.push((tick, decode_label(b))),
                    MetaMessage::Tempo(t) => raw.tempos.push((tick, t.as_int())),
                    MetaMessage::TimeSignature(n, d, c, b) => {
                        raw.time_sigs.push((tick, n, d, c, b))
                    }
                    _ => {}
                }
            }
        }
    }
    // Stable sorts: same-tick events keep track order, then file order.
    raw.markers.sort_by_key(|e| e.0);
    raw.cues.sort_by_key(|e| e.0);
    raw.tempos.sort_by_key(|e| e.0);
    raw.time_sigs.sort_by_key(|e| e.0);
    raw
}

/// Converts absolute ticks to seconds.
enum Clock {
    /// Piecewise-constant tempo: segments of (start tick, start seconds, seconds per tick).
    Metrical { segments: Vec<(u64, f64, f64)> },
    /// SMPTE: fixed ticks per second.
    Timecode { ticks_per_second: f64 },
}

impl Clock {
    fn metrical(ticks_per_quarter: u16, tempos: &[(u64, u32)]) -> Result<Self, String> {
        if ticks_per_quarter == 0 {
            return Err("ticks per quarter note is zero".into());
        }
        let tpq = f64::from(ticks_per_quarter);
        let sec_per_tick = |us: u32| us as f64 / 1_000_000.0 / tpq;
        let mut segments = vec![(0u64, 0.0f64, sec_per_tick(DEFAULT_US_PER_QUARTER))];
        for &(tick, us) in tempos {
            let &(start_tick, start_sec, spt) = segments.last().expect("non-empty");
            let seg = (
                tick,
                start_sec + (tick - start_tick) as f64 * spt,
                sec_per_tick(us),
            );
            if tick == start_tick {
                // Same tick as previous change (or tick 0 default): last one wins.
                *segments.last_mut().expect("non-empty") = seg;
            } else {
                segments.push(seg);
            }
        }
        Ok(Clock::Metrical { segments })
    }

    fn timecode(fps: Fps, subframes: u8) -> Result<Self, String> {
        if subframes == 0 {
            return Err("SMPTE ticks per frame is zero".into());
        }
        let frames_per_second = match fps {
            Fps::Fps24 => 24.0,
            Fps::Fps25 => 25.0,
            // 29.97 drop-frame runs at 30000/1001 frames per real second.
            Fps::Fps29 => 30_000.0 / 1_001.0,
            Fps::Fps30 => 30.0,
        };
        Ok(Clock::Timecode {
            ticks_per_second: frames_per_second * f64::from(subframes),
        })
    }

    fn seconds(&self, tick: u64) -> f64 {
        match self {
            Clock::Timecode { ticks_per_second } => tick as f64 / ticks_per_second,
            Clock::Metrical { segments } => {
                // Last segment starting at or before `tick`.
                let idx = segments.partition_point(|s| s.0 <= tick).saturating_sub(1);
                let (start_tick, start_sec, spt) = segments[idx];
                start_sec + (tick - start_tick) as f64 * spt
            }
        }
    }
}

fn parse_timeline(bytes: &[u8]) -> Result<MidiTimeline, String> {
    let smf = Smf::parse(bytes).map_err(|e| e.to_string())?;
    let raw = collect_events(&smf);

    let (clock, ticks_per_quarter) = match smf.header.timing {
        Timing::Metrical(tpq) => (
            Clock::metrical(tpq.as_int(), &raw.tempos)?,
            Some(tpq.as_int()),
        ),
        Timing::Timecode(fps, sub) => (Clock::timecode(fps, sub)?, None),
    };

    let (marker_kind, source) = if raw.markers.is_empty() && !raw.cues.is_empty() {
        (MarkerKind::CuePoint, raw.cues)
    } else {
        (MarkerKind::Marker, raw.markers)
    };

    Ok(MidiTimeline {
        ticks_per_quarter,
        markers: source
            .into_iter()
            .map(|(tick, label)| TimelineMarker {
                tick,
                seconds: clock.seconds(tick),
                label,
            })
            .collect(),
        marker_kind,
        tempo_changes: raw
            .tempos
            .iter()
            .map(|&(tick, us)| TempoChange {
                tick,
                seconds: clock.seconds(tick),
                micros_per_quarter: us,
            })
            .collect(),
        time_signatures: raw
            .time_sigs
            .iter()
            .map(|&(tick, n, d, c, b)| TimeSignature {
                tick,
                seconds: clock.seconds(tick),
                numerator: n,
                denominator: 1u32.checked_shl(u32::from(d)).unwrap_or(0),
                clocks_per_click: c,
                thirty_seconds_per_quarter: b,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use midly::num::{u15, u24, u28};
    use midly::{Format, Header, TrackEvent};
    use std::path::PathBuf;

    fn meta(delta: u32, m: MetaMessage<'static>) -> TrackEvent<'static> {
        TrackEvent {
            delta: u28::new(delta),
            kind: TrackEventKind::Meta(m),
        }
    }

    fn eot() -> TrackEvent<'static> {
        meta(0, MetaMessage::EndOfTrack)
    }

    fn write_smf(dir: &tempfile::TempDir, name: &str, smf: &Smf) -> PathBuf {
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    /// Format 1, 480 tpq. Track 0: 4/4 at 0, 120 BPM at 0, 60 BPM at tick 1920 (bar 2),
    /// 3/4 at tick 1920. Track 1: markers, including two at the same tick
    /// to check that sorting is stable.
    #[test]
    fn format1_tempo_change_and_markers() {
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::Parallel,
            Timing::Metrical(u15::new(480)),
        ));
        smf.tracks.push(vec![
            meta(0, MetaMessage::TimeSignature(4, 2, 24, 8)),
            meta(0, MetaMessage::Tempo(u24::new(500_000))),
            meta(1920, MetaMessage::Tempo(u24::new(1_000_000))),
            meta(0, MetaMessage::TimeSignature(3, 2, 24, 8)),
            eot(),
        ]);
        smf.tracks.push(vec![
            meta(0, MetaMessage::Marker(b"Start")),
            meta(480, MetaMessage::Marker(b"  Half  ")), // 0.5 s
            meta(1440, MetaMessage::Marker(b"Change")),  // tick 1920 = 2.0 s
            meta(480, MetaMessage::Marker(b"After")),    // +1 quarter at 60 BPM = 3.0 s
            meta(0, MetaMessage::Marker(b"Tie")),        // same tick, keeps file order
            meta(4800, MetaMessage::Marker(b"End")),     // +10 quarters = 13.0 s
            eot(),
        ]);
        let path = write_smf(&dir, "f1.mid", &smf);

        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        let got: Vec<(&str, f64)> = markers
            .iter()
            .map(|m| (m.label.as_str(), m.position.value()))
            .collect();
        let expected = [
            ("Start", 0.0),
            ("Half", 0.5),
            ("Change", 2.0),
            ("After", 3.0),
            ("Tie", 3.0),
            ("End", 13.0),
        ];
        assert_eq!(got.len(), expected.len());
        for ((gl, gs), (el, es)) in got.iter().zip(expected.iter()) {
            assert_eq!(gl, el);
            assert_close(*gs, *es);
        }

        let tl = MidiMarkerSource::read_timeline(&path).unwrap();
        assert_eq!(tl.ticks_per_quarter, Some(480));
        assert_eq!(tl.marker_kind, MarkerKind::Marker);
        assert_eq!(tl.tempo_changes.len(), 2);
        assert_close(tl.tempo_changes[1].seconds, 2.0);
        assert_close(tl.tempo_changes[1].bpm(), 60.0);
        assert_eq!(tl.time_signatures.len(), 2);
        assert_eq!(
            (
                tl.time_signatures[0].numerator,
                tl.time_signatures[0].denominator
            ),
            (4, 4)
        );
        assert_eq!(
            (
                tl.time_signatures[1].numerator,
                tl.time_signatures[1].denominator
            ),
            (3, 4)
        );
        assert_eq!(tl.time_signatures[1].tick, 1920);
        assert_close(tl.time_signatures[1].seconds, 2.0);
    }

    #[test]
    fn default_tempo_and_tempo_in_other_track_and_time_sorting() {
        // No tempo before tick 960 -> 120 BPM default; tempo event lives in track 1.
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::Parallel,
            Timing::Metrical(u15::new(96)),
        ));
        smf.tracks.push(vec![
            meta(960, MetaMessage::Marker(b"B")), // 10 quarters at 120 = 5.0 s
            meta(96, MetaMessage::Marker(b"D")),  // tempo 240 BPM from 960: +0.25 s
            eot(),
        ]);
        smf.tracks.push(vec![
            meta(96, MetaMessage::Marker(b"A")), // 0.5 s
            meta(864, MetaMessage::Tempo(u24::new(250_000))),
            eot(),
        ]);
        let path = write_smf(&dir, "t.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        let labels: Vec<&str> = markers.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["A", "B", "D"]);
        assert_close(markers[0].position.value(), 0.5);
        assert_close(markers[1].position.value(), 5.0);
        assert_close(markers[2].position.value(), 5.25);
    }

    #[test]
    fn format0_single_track() {
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Metrical(u15::new(480)),
        ));
        smf.tracks.push(vec![
            meta(0, MetaMessage::Tempo(u24::new(600_000))), // 100 BPM
            meta(480, MetaMessage::Marker(b"one")),
            eot(),
        ]);
        let path = write_smf(&dir, "f0.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        assert_eq!(markers.len(), 1);
        assert_close(markers[0].position.value(), 0.6);
    }

    #[test]
    fn smpte_timing_ignores_tempo() {
        let dir = tempfile::tempdir().unwrap();
        // 25 fps * 40 subframes = 1000 ticks per second.
        let mut smf = Smf::new(Header::new(
            Format::Parallel,
            Timing::Timecode(Fps::Fps25, 40),
        ));
        smf.tracks.push(vec![
            meta(500, MetaMessage::Tempo(u24::new(1_000_000))),
            eot(),
        ]);
        smf.tracks.push(vec![
            meta(250, MetaMessage::Marker(b"a")),
            meta(1250, MetaMessage::Marker(b"b")),
            eot(),
        ]);
        let path = write_smf(&dir, "smpte.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        assert_close(markers[0].position.value(), 0.25);
        assert_close(markers[1].position.value(), 1.5);
        assert_eq!(
            MidiMarkerSource::read_timeline(&path)
                .unwrap()
                .ticks_per_quarter,
            None
        );
    }

    #[test]
    fn smpte_29_97_uses_ntsc_rate() {
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Timecode(Fps::Fps29, 100),
        ));
        smf.tracks
            .push(vec![meta(3000, MetaMessage::Marker(b"x")), eot()]);
        let path = write_smf(&dir, "ntsc.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        assert_close(
            markers[0].position.value(),
            3000.0 / (100.0 * 30_000.0 / 1_001.0),
        );
    }

    #[test]
    fn cue_points_used_only_without_markers() {
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Metrical(u15::new(480)),
        ));
        smf.tracks.push(vec![
            meta(480, MetaMessage::CuePoint(b"cue1")),
            meta(480, MetaMessage::CuePoint(b"cue2")),
            eot(),
        ]);
        let path = write_smf(&dir, "cues.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        let labels: Vec<&str> = markers.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["cue1", "cue2"]);
        assert_close(markers[1].position.value(), 1.0);
        assert_eq!(
            MidiMarkerSource::read_timeline(&path).unwrap().marker_kind,
            MarkerKind::CuePoint
        );

        // With at least one marker present, cue points are ignored.
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Metrical(u15::new(480)),
        ));
        smf.tracks.push(vec![
            meta(0, MetaMessage::CuePoint(b"cue")),
            meta(480, MetaMessage::Marker(b"mark")),
            eot(),
        ]);
        let path = write_smf(&dir, "mixed.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].label, "mark");
    }

    #[test]
    fn non_utf8_labels_are_decoded_lossily() {
        let dir = tempfile::tempdir().unwrap();
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Metrical(u15::new(480)),
        ));
        // Latin-1 "Café" plus trailing NUL padding some DAWs emit.
        smf.tracks
            .push(vec![meta(0, MetaMessage::Marker(b" Caf\xe9\0 ")), eot()]);
        let path = write_smf(&dir, "latin1.mid", &smf);
        let markers = MidiMarkerSource::new().read_markers(&path).unwrap();
        assert_eq!(markers[0].label, "Caf\u{FFFD}");
    }

    #[test]
    fn missing_file_is_io_error_with_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope.mid");
        match MidiMarkerSource::new().read_markers(&path) {
            Err(PortError::Io { path: p, .. }) => assert!(p.contains("nope.mid")),
            other => panic!("expected Io error, got {other:?}"),
        }
    }

    #[test]
    fn garbage_is_invalid_format_with_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.mid");
        std::fs::write(&path, b"definitely not midi").unwrap();
        match MidiMarkerSource::new().read_markers(&path) {
            Err(PortError::InvalidFormat { path: p, .. }) => assert!(p.contains("bad.mid")),
            other => panic!("expected InvalidFormat error, got {other:?}"),
        }
    }
}
