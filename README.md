<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/cuecut-lockup-cream.svg">
    <img alt="cuecut" src="assets/brand/cuecut-lockup-ink.svg" height="56">
  </picture>
</h1>

**Audio, ready for play.**

Desktop tool (Rust + [GPUI](https://www.gpui.rs/)) that cuts one long WAV recording into
individual, loudness-normalised asset files, using in/out markers from a MIDI file exported
from your DAW.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the crate layout (clean architecture / DDD).

## Usage

1. **Create a project** with **New** in the sidebar. A project stores:
   * **Name**
   * **Asset prefix**: put in front of every output file name (optional), e.g. `VO_Guide`
   * **Output folder**: where the sliced WAVs are written (**Choose…**)
   * An **ordered list of assets**: each has a name, a target loudness in LUFS
     (-70 to 0, default -14) and a **Normalise** checkbox (on by default).
     Untick it to write that asset exactly as recorded, with no gain; its target is kept
     for when you tick it again. **Select all** / **Deselect all** above the table set it
     for every asset.
2. Edit the asset table. Drag a row's handle to reorder (or press ⌥↑/⌥↓, Alt+↑/Alt+↓ on
   Windows, from a field in the row), **+ Add asset** to add, and **Remove** to delete.
   The order matters: asset 1 gets the first marker pair, asset 2 the second, and so on.
   Invalid values (empty or duplicate names, characters not allowed in file names,
   LUFS out of range) are shown in red next to the field. Click **Save** to save the project.
3. In **Process**, choose the **MIDI** file and the **WAV** file. When you pick the MIDI file,
   every marker is listed in time order with a checkbox. A MIDI file can hold more markers
   than you need, so **check the in and out marker of each asset** (an even number); each
   checked marker shows its role and pair number (In 1, Out 1, In 2, ...). The app
   pre-checks a best guess: markers whose labels match the project's asset names (after
   the asset prefix), otherwise prefixed markers that pair up by label
   (`mus_x_punch_1_in` / `mus_x_punch_1_out`), otherwise every marker if the count is even.
   A line under the count says which rule was used. **Use suggestion** re-applies the
   guess, **Check all** and **Uncheck all** do what they say. Your checks are kept when you edit
   the prefix or assets; they are only replaced when you pick a MIDI file again.
   Below the list, a preview shows each region formed by the checked markers next to the
   asset it maps to, which is exactly what Process slices.
   If the project has no assets yet, **Create N assets from checked markers** adds one
   asset per checked pair, named from the labels with the prefix removed
   (`<prefix>punch_1_in` + `<prefix>punch_1_out` gives `punch_1`, target -14 LUFS), and
   saves the project. If the project has assets but none match the labels, the same
   offer is available as a smaller link.
4. Click **Process**. Processing runs in the background and shows progress. When it
   finishes, a results screen lists every file with its loudness, measured by reading the
   written file back from disk. It also shows the source loudness, applied gain, target, how far
   the file is from its target, and a status: on target (within ±0.5 LU), off target, clipped,
   failed (with the reason), or as recorded (normalisation off, no gain applied). Press **Done** or Esc to go back to the project. **View
   results** in the Process section opens the screen again.

**Duplicate** copies the selected project's saved state (with new IDs) as "<name> copy".
**Delete** removes the project file after you confirm.

Projects are saved as one JSON file per project (`<uuid>.json`, `schema_version: 2`) in:

| OS      | Location                                          |
|---------|---------------------------------------------------|
| macOS   | `~/Library/Application Support/cuecut/projects` |
| Windows | `%APPDATA%\cuecut\data\projects`              |

To use a different folder, set the `CUECUT_PROJECTS_DIR` environment variable.

Version 1 files (from builds before the **Normalise** checkbox) still open, with every
asset normalised, and are saved back as version 2. Builds older than that refuse version 2
files, so update cuecut before opening a project someone saved with a newer build.

## MIDI expectations

* Regions come from **marker meta events** (`FF 06`) on any track. If the file has no
  markers at all, **cue points** (`FF 07`) are used instead.
* Markers are converted from ticks to seconds using the file's **tempo map**, so tempo
  changes are handled. Before the first tempo event the MIDI default of 120 BPM applies.
  SMPTE timecode files are supported too. Export the MIDI from the same session and start position as the WAV,
  so that time 0 is the same in both files.
* Only **checked** markers are used. They are sorted by time and **paired in order**: the
  1st and 2nd checked markers form region 1 (in, out), the 3rd and 4th form region 2, and
  so on. Labels are used for the pre-check and for naming new assets, never for pairing.
* Rules:
  * there must be an even, non-zero number of checked markers;
  * each out marker must come strictly after its in marker;
  * regions must not overlap (touching is allowed);
  * the number of regions must equal the number of assets in the project;
  * no region can end after the end of the WAV.

  If any rule is broken, processing stops before any file is written.

## Output

* File name: `<prefix>_<asset>.wav`, for example `VO_Guide_Attack_01.wav`. The `_` is left
  out when the prefix is empty or already ends in `_`, `-`, `.` or a space.
* The sample rate, channel count and sample format of the source WAV are kept.
* Each normalised slice gets one gain of `target − measured` dB, where measured is the integrated
  loudness from ITU-R BS.1770 / EBU R128. If the gain pushes an integer-format file above
  0 dBFS, the samples are clipped and the report flags it. A slice with normalisation off
  is written unchanged, and its loudness is still measured and reported.
* A slice that is silent, or too short to measure, is reported as failed, whether or not it
  is normalised: it usually means the markers are in the wrong place. The other assets
  are still processed.

## Building

Requires a recent stable Rust toolchain ([rustup](https://rustup.rs)).

```sh
cargo build --release -p app        # binary: target/release/cuecut(.exe)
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

## Packaging and app icon

The icons live in `assets/icons/` and are generated from the cuecut mark (cream disc on a
near-black tile), drawn in code by `scripts/brand-mark.swift`:

| File | Used for |
| --- | --- |
| `AppIcon.icns` | macOS app bundle. Rounded-square tile on the Big Sur+ icon grid, 16–1024 px incl. @2x. |
| `app.ico` | Windows exe. 16, 24, 32, 48, 64, 128 and 256 px. |
| `app-1024.png` | 1024 px macOS master, for docs. |

To regenerate them after changing the source artwork, run on a Mac:

```sh
scripts/make-icons.sh   # needs only the Xcode CLT (sips, iconutil, swift) and python3
```

### Brand artwork

`assets/brand/` holds the cuecut artwork. Everything there is generated, so edit the scripts
rather than the files:

| File | Made by |
| --- | --- |
| `cuecut-mark.svg` | `swift scripts/brand-mark.swift svg assets/brand/cuecut-mark.svg` |
| `cuecut-wordmark.svg` | `python3 -I scripts/wordmark.py Poppins-ExtraBold.ttf assets/brand/cuecut-wordmark.svg` |
| `cuecut-lockup-{ink,cream}.svg` | Mark plus wordmark, for this README. |

The wordmark is outlined from [Poppins](https://github.com/google/fonts/tree/main/ofl/poppins)
ExtraBold (SIL Open Font License, see `assets/brand/Poppins-OFL.txt`). It is the closest open match
to the brand sheet's lettering. Swap in the real logo artwork when it exists, and update
`WORDMARK_ASPECT` in `crates/app/src/assets.rs` if the proportions change. The app embeds
the SVGs, so it needs no font at runtime.

### macOS app bundle

```sh
scripts/bundle-macos.sh         # target/release/bundle/osx/cuecut.app
scripts/bundle-macos.sh --zip   # also writes cuecut-<version>-macos.zip (ditto)
```

The script builds `--release` and assembles the `.app` by hand: bundle ID
`io.github.owain-williams.cuecut`, version from `Cargo.toml`, `AppIcon.icns`,
`NSHighResolutionCapable`, minimum macOS 11.0.

The bundle is **not code signed or notarized** yet. The script has a marked placeholder
step for `codesign` and `notarytool` once a Developer ID is available. Until then, open a
downloaded copy with right-click → Open, or clear the quarantine flag:
`xattr -dr com.apple.quarantine "cuecut.app"`.

### Windows exe

`crates/app/build.rs` uses the [`winresource`](https://crates.io/crates/winresource) crate
to embed `app.ico` and version info (product name, description, version from
`Cargo.toml`) into `cuecut.exe`. It needs nothing extra beyond the MSVC
toolchain above. On other platforms `build.rs` does nothing.

### CI

CI (`.github/workflows/ci.yml`) runs fmt, clippy, tests and a release build on macOS and
Windows. It uploads these artifacts:

* `cuecut-macos`: the zipped, unsigned `cuecut.app`.
* `cuecut-windows`: `cuecut.exe` with the icon embedded.

#### Releases

When both builds pass on a push to `main` (or a manual run of the workflow on `main`), the
`release` job publishes a GitHub Release tagged `v<version>-build.<run number>`, e.g.
`v0.1.0-build.42`, where `<version>` comes from `Cargo.toml`. It attaches:

* `cuecut-<version>-macos.zip`
* `cuecut-<version>-windows-x64.exe`
* `SHA256SUMS.txt`

The release notes are generated from the merged PRs since the previous release. Pull
requests build and test but never publish a release. To change the version shown in the
tag, bump `version` under `[workspace.package]` in `Cargo.toml`.

## Licence

Copyright (C) 2026 Owain Williams

cuecut is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3
of the License, or (at your option) any later version. See [LICENSE](LICENSE) for the full text.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY;
without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

### Name and logo

The GPL covers the code and the files in this repository, but it does not give you any
rights to the name "cuecut" or the cuecut logo. The logo files in [`assets/brand/`](assets/brand/)
are included so the app can be built, not as permission to use the branding. You are free to
fork, modify and redistribute the software under the GPL, but if you distribute a modified
version, please give it a different name and logo so it isn't confused with the original.
