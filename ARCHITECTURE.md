# Riot Asset Slicer — architecture

Clean architecture, dependency arrows point inward only:

```
app (GPUI UI + composition root)
  ├─> infra-midi         (MarkerSource: MIDI markers -> seconds via tempo map)
  ├─> infra-audio        (AudioReader / AudioWriter / LoudnessMeter)
  ├─> infra-persistence  (ProjectRepository: JSON files)
  └─> application        (use cases: ProcessProject, ProjectService; ports)
          └─> domain     (Project aggregate, AssetDefinition, Lufs, marker pairing, slice planning)
```

* `domain` has no IO and no framework deps.
* `application` depends only on `domain` and defines the port traits.
* `infra-*` implement ports; they never depend on each other or on `app`.
* `app` is the only crate that knows GPUI and the only place adapters are wired together.

## Ubiquitous language
* **Project** (aggregate root): name, asset prefix, output folder, *ordered* asset definitions. Duplicatable.
* **Asset definition**: name + target LUFS. Position in the list = which marker pair it gets.
* **Marker**: a MIDI marker meta event, resolved to seconds through the MIDI tempo map.
* **Region**: an in/out marker pair (markers sorted by time, paired 1-2, 3-4, ...).
* **Slice job**: region + asset + output file name `<prefix>_<asset>.wav`.
* **Process**: slice WAV per job, measure integrated loudness (BS.1770), apply gain `target - measured` dB, write.
