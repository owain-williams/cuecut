# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

Native desktop app (Rust + GPUI, gpui-component) for macOS and Windows. Not a web app: no browser, no HTML/CSS.

## Users

Game audio designers: in-house sound designers and composers delivering music and SFX as game-ready assets. They reach for cuecut at the end of a DAW session, when one long bounced recording (marked up with MIDI markers) has to become many individually named, loudness-normalised files, often in large batches and under delivery pressure.

## Product Purpose

cuecut cuts one long WAV into individual asset files using in/out markers from a MIDI file exported from the same DAW session, names each file from the project's asset list, and normalises each slice to its own target loudness. It replaces hand-cutting, hand-naming and per-file loudness passes. Success means a designer can go from a finished session to a folder of correctly named, on-target files in minutes, and trust the result without re-checking every file in another tool.

## Positioning

An internal studio tool, not a commercial product. It does one job end to end: markers in the DAW decide the cuts, the project's ordered asset list decides the names, and every output's loudness is measured by reading the written file back from disk, so what the results screen reports is what was actually delivered.

## Operating Context

- Input: a WAV and a MIDI file exported from the same DAW session and start position, so time 0 matches. Markers are MIDI marker meta events (cue points as fallback), converted to seconds through the tempo map.
- A **project** is reused across sessions: name, optional asset prefix, output folder, and an ordered list of assets (name + target LUFS). Order decides which marker pair each asset gets.
- Workflow: pick or create a project, choose MIDI and WAV, check the in/out markers to use (the app pre-checks a best guess), review the region-to-asset preview, Process, then read the results screen (on target / off target / clipped / failed per file).
- Projects are local JSON files; output goes to a local folder.

## Capabilities and Constraints

- Loudness: integrated loudness per ITU-R BS.1770 / EBU R128; one gain of `target - measured` dB per slice; source sample rate, channels and format are kept. "On target" means within ±0.5 LU.
- Validation runs before anything is written: even, non-zero marker count; out after in; no overlaps; region count equals asset count; no region past the end of the WAV.
- **macOS and Windows parity.** Both platforms are first-class; nothing ships on one only.
- **Fully offline.** No accounts, telemetry or network calls; files never leave the machine.
- **Exact, trustworthy loudness.** Measured values are shown honestly, read back from the written files, and never rounded or styled into looking fine.
- **Keyboard-first.** Every action must be reachable from the keyboard, for people processing large batches.
- Distribution: internal studio tool. No public release, store listing, pricing or marketing is planned. Code signing and notarisation are not set up yet.

## Brand Commitments

- Name: **cuecut**, always lowercase. Tagline: "Audio, ready for play."
- Identity comes from the user's cuecut brand sheet: a circular mark with a band cut through it in three "///" slices, a heavy geometric lowercase wordmark, and a palette of cream, near-black, red-orange, amber and teal. Generated artwork lives in `assets/brand/` (mark via `scripts/brand-mark.swift`, wordmark via `scripts/wordmark.py`).
- The wordmark is a stand-in outlined from Poppins ExtraBold (OFL) until real logo artwork exists.
- No Riot Games names, logos, colours or other IP anywhere. The tool originated there and must carry none of it.

## Evidence on Hand

- Product docs: `README.md` (usage, MIDI expectations, output rules) and `ARCHITECTURE.md` (crate layout, ubiquitous language).
- Brand artwork in `assets/brand/`; app icons in `assets/icons/`.
- No users, testimonials, metrics, case studies or screenshots exist for publication. Do not invent any.

## Product Principles

1. **Trust over polish.** A designer must be able to believe every number on screen; honesty about clipped, off-target or failed files beats a reassuring summary.
2. **Fail before writing.** Problems surface before any file is touched, with the reason and the fix.
3. **Batch speed.** Optimise for someone doing this many times a day: keyboard paths, remembered projects, sensible pre-selection.
4. **The DAW is the source of truth.** Markers decide cuts and the asset list decides names; cuecut never guesses silently.
5. **Local and private.** Everything stays on the user's machine.
