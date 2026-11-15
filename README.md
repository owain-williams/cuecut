# Riot Asset Slicer

Desktop tool (Rust + [GPUI](https://www.gpui.rs/)) that cuts one long WAV recording into
individual, loudness-normalised asset files, using in/out markers from a MIDI file exported
from your DAW.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the crate layout (clean architecture / DDD).

## Usage

1. **Create a project** with **New** in the sidebar. A project stores:
   * **Name**
   * **Asset prefix**: put in front of every output file name (optional), e.g. `VO_Ahri`
   * **Output folder**: where the sliced WAVs are written (**Choose…**)
   * An **ordered list of assets**: each has a name and a target loudness in LUFS
     (-70 to 0, default -16).
2. Edit the asset table. Use ▲/▼ to reorder, **+ Add asset** to add, and **Remove** to delete.
   The order matters: asset 1 gets the first marker pair, asset 2 the second, and so on.
   Invalid values (empty or duplicate names, characters not allowed in file names,
   LUFS out of range) are shown in red next to the field. Click **Save** to save the project.
3. In **Process**, choose the **MIDI** file and the **WAV** file. When you pick the MIDI file,
   a preview shows every detected region next to the asset it maps to. It highlights a
   region count that differs from the asset count, and any marker errors.
4. Click **Process**. Processing runs in the background and shows progress. When it
   finishes, a report table lists for each asset: in/out time, measured LUFS, applied gain,
   final LUFS, a warning if the audio clipped, and the reason for any failure.

**Duplicate** copies the selected project's saved state (with new IDs) as "<name> copy".
**Delete** removes the project file after you confirm.

Projects are saved as one JSON file per project (`<uuid>.json`, `schema_version: 1`) in:

| OS      | Location                                                        |
|---------|-----------------------------------------------------------------|
| macOS   | `~/Library/Application Support/com.Riot.AssetSlicer/projects`   |
| Windows | `%APPDATA%\Riot\AssetSlicer\data\projects`                      |

To use a different folder, set the `RIOT_ASSET_SLICER_PROJECTS_DIR` environment variable.

## MIDI expectations

* Regions come from **marker meta events** (`FF 06`) on any track. If the file has no
  markers at all, **cue points** (`FF 07`) are used instead.
* Markers are converted from ticks to seconds using the file's **tempo map**, so tempo
  changes are handled. Before the first tempo event the MIDI default of 120 BPM applies.
  SMPTE timecode files are supported too. Export the MIDI from the same session and start position as the WAV,
  so that time 0 is the same in both files.
* Markers are sorted by time and **paired in order**: the 1st and 2nd markers form region 1
  (in, out), the 3rd and 4th form region 2, and so on. Marker labels are only for display.
* Rules:
  * there must be an even, non-zero number of markers;
  * each out marker must come strictly after its in marker;
  * regions must not overlap (touching is allowed);
  * the number of regions must equal the number of assets in the project;
  * no region can end after the end of the WAV.

  If any rule is broken, processing stops before any file is written.

## Output

* File name: `<prefix>_<asset>.wav`, for example `VO_Ahri_Attack_01.wav`. The `_` is left
  out when the prefix is empty or already ends in `_`, `-`, `.` or a space.
* The sample rate, channel count and sample format of the source WAV are kept.
* Each slice gets one gain of `target − measured` dB, where measured is the integrated
  loudness from ITU-R BS.1770 / EBU R128. If the gain pushes an integer-format file above
  0 dBFS, the samples are clipped and the report flags it.
* A slice that is silent, or too short to measure, is reported as failed. The other assets
  are still processed.

## Building

Requires a recent stable Rust toolchain ([rustup](https://rustup.rs)).

```sh
cargo build --release -p app        # binary: target/release/riot-asset-slicer(.exe)
cargo test --workspace
cargo run -p app                    # run the app in debug
```

### macOS

* Install the Xcode command line tools: `xcode-select --install`. Full Xcode is recommended.
* The app enables GPUI's `runtime_shaders` feature on macOS, so the build does **not** need
  the separately downloaded Metal Toolchain.

### Windows

* Install the **MSVC** toolchain: Visual Studio 2022 Build Tools with the
  "Desktop development with C++" workload and a Windows 10/11 SDK.
* Use the default `x86_64-pc-windows-msvc` Rust target.
* Release builds use the Windows GUI subsystem, so no console window opens.

CI (`.github/workflows/ci.yml`) runs fmt, clippy, tests and a release build on macOS and
Windows. It uploads the binaries as artifacts.
