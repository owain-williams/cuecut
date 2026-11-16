# cuecut — architecture

Clean architecture, dependency arrows point inward only:

```
app (GPUI UI + composition root)
  ├─> infra-midi         (MarkerSource: MIDI markers -> seconds via tempo map)
  ├─> infra-audio        (AudioReader / AudioWriter / LoudnessMeter)
  ├─> infra-persistence  (ProjectRepository: JSON files)
  └─> application        (use cases: ProcessProject, ProjectService; ports)
          └─> domain     (Project aggregate, AssetDefinition, Lufs, marker selection + pairing, slice planning)
```

* `domain` has no IO and no framework deps.
* `application` depends only on `domain` and defines the port traits.
* `infra-*` implement ports; they never depend on each other or on `app`.
* `app` is the only crate that knows GPUI and the only place adapters are wired together.

## Ubiquitous language
* **Project** (aggregate root): name, asset prefix, output folder, *ordered* asset definitions. Duplicatable.
* **Asset definition**: name + target LUFS + *normalise* flag (off = written as recorded, no gain; the target is kept). Position in the list = which marker pair it gets.
* **Marker**: a MIDI marker meta event, resolved to seconds through the MIDI tempo map.
* **Marker selection**: all markers of one MIDI file (time order) plus a *checked* flag each. A MIDI may hold more markers than the project needs; the user checks an even number. The app pre-checks a best guess: labels matching the project's asset names (after the asset prefix), else prefixed labels paired by common stem, else all markers when the count is even. New asset definitions can be created from the checked pairs, named from their labels (prefix stripped, common stem: `<prefix>punch_1_in` + `<prefix>punch_1_out` -> `punch_1`).
* **Region**: an in/out pair of *checked* markers (checked markers sorted by time, paired 1-2, 3-4, ...). Unchecked markers are ignored.
* **Slice job**: region + asset + output file name `<prefix>_<asset>.wav`.
* **Process**: slice WAV per job, measure integrated loudness (BS.1770), apply gain `target - measured` dB (only for assets with *normalise* on), write.
