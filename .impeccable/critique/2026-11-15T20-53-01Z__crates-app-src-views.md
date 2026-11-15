---
target: crates/app/src/views
total_score: 25
max_score: 40
na_heuristics: 
p0_count: 0
p1_count: 3
target_identity: "file:/Users/owainwilliams/orca/workspaces/riot-asset-slicer/Remove-Branding/crates/app/src/views"
timestamp: 2026-11-15T20-53-01Z
slug: crates-app-src-views
---
Method: dual-agent (A: design review · B: detector and code checks)

## Design Health Score
| # | Heuristic | Score | Key Issue |
|---|---|---|---|
| 1 | Visibility of System Status | 3 | Good progress text and save state; selected project only stock grey once the list loses focus |
| 2 | Match System / Real World | 3 | Audio-native terms; "→ Asset", "no asset (ignored)" read like code |
| 3 | User Control and Freedom | 2 | No way to cancel a run; Remove asset fires in one click with no undo |
| 4 | Consistency and Standards | 2 | Breaks own One Blade and Tabular rules; Show in Finder has two styles; no Windows menu bar |
| 5 | Error Prevention | 3 | Checks run before anything is written; Process disabled with reason; overwrite confirm |
| 6 | Recognition Rather Than Recall | 3 | Pre-check reasons help; MIDI/WAV lost on project switch; ⌥↑/↓ tooltip-only |
| 7 | Flexibility and Efficiency | 2 | No file drop, no file-picker shortcuts, no bulk asset entry, no marker arrow keys |
| 8 | Aesthetic and Minimalist Design | 3 | Calm and flat; repeated crimson Remove outlines; Process far down the page |
| 9 | Error Recovery | 2 | Best messages excellent; 15 name a problem with no fix; Rust syntax and debug quotes leak |
| 10 | Help and Documentation | 2 | Inline hints good; no Help menu, no README link, bare About |
| **Total** | | **25/40** | **Acceptable** |

## Design Specificity Verdict
Specific parts in a generic frame: results screen (deviation meter, read-back loudness, clipped advice) and marker pre-check reasoning are product-specific; the Project/Assets/Process card stack, New/Duplicate/Delete row and Choose… buttons are generic. Detector printed [] / exit 0, but it reads HTML/CSS and likely scanned zero Rust files, so treat it as not run. Assessment B's checks against DESIGN.md's rules confirmed the review and added a contrast failure, status colours used outside their meaning, and Riot IP.

## Priority Issues
- [P1] Riot IP remains: placeholder "e.g. VO_Ahri (optional)" (project_editor/mod.rs:130); README:20,86; domain project.rs, marker_selection.rs, infra-persistence tests (16 places). Fix: neutral examples everywhere. Command: clarify.
- [P1] Results headline reports writes, not outcomes (state/process.rs:164 "200 files written" with 40 off target). Fix: "200 files written · 40 need attention" / "…all on target"; problems sorted first. Command: clarify, polish.
- [P1] Batch speed / keyboard-first gaps: no file drop, no Choose… shortcuts, Add asset doesn't focus the new row, no paste of asset names, marker list has no arrow/Space handling, no run cancel, focus lost after Esc on results (mod.rs:642), New/Duplicate don't move focus, no Windows menu bar. Command: harden.
- [P2] Design-rule breaks: New/Save/Process/Create/Done all filled Ember (DESIGN.md also contradicts itself, per area vs per screen); region In/Out/Length and LUFS inputs not tabular or right-aligned (process_panel.rs:155-157,174; asset_table.rs:213); selected project uses stock sidebar_accent grey (sidebar.rs:41); teal on "Saved." and valid-selection text (form.rs:30, marker_picker.rs:51); marker prefix at 0.75 opacity 3.81:1 / 3.07:1 in light mode (marker_picker.rs:165). Command: polish.
- [P2] Programmer-language errors: "(-70.0 ..= 0.0)", {raw:?}, unspecified invalid characters, raw MIDI parser errors, "-inf"; 15 messages with no recovery step; check/select, pair/region/slice, process/run drift. Command: clarify.

## Persona Red Flags
- Alex: no bulk import or multi-remove, no file shortcuts, ⌘↩ tooltip-only, no range select, no CSV of results, MIDI/WAV forgotten on project switch.
- Sam: 40 markers = 40 Tabs; focus and selection look identical in the project list; focus lost after Esc; paths and shortcuts hover-only; disabled Process looks muddy in dark mode.
- Designer delivering 200 files: asset list is the bottleneck, Create-from-markers shrinks to a faint link once assets exist; marker list capped at ~10 rows; 200-row region table pushes Process down; no cancel; headline hides 40 amber rows.

## Minor Observations
Typed "+" in Add asset; double spaces in "Selected regions"; Show in Finder style differs between screens; empty state says the same thing twice with no ⌘N hint; duplicated asset help text; switching project discards results silently; bare About box; demo data "mus_scc_yorick" / "Riot Test Out" is user data.

## Questions to Consider
- Should the Project card collapse once set up, with the editor opening on "drop MIDI + WAV"?
- Is "written" the right success state when 40/200 are off target? Offer "Re-run off-target files"?
- Should marker labels be the default source of names, with the asset list only as an override?
