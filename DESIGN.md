---
name: cuecut
description: Audio, ready for play.
colors:
  ember: "#DB2A02"
  ember-hover: "#C72602"
  ember-active: "#B82302"
  char: "#120F0E"
  ash-cream: "#F8EAD3"
  deep-teal: "#20615B"
  deep-teal-dark: "#5FB3A8"
  amber-glow: "#9A5800"
  amber-glow-dark: "#EE9525"
  cinder-crimson: "#9F1239"
  cinder-crimson-hover: "#881337"
  cinder-crimson-dark: "#FB7185"
  paper: "#FFFFFF"
  ash: "#F5F5F4"
  smoke: "#5E5956"
  hairline: "#E5E5E5"
  charcoal: "#141212"
  soot: "#0E0C0C"
  bone: "#F5F3F1"
  pale-smoke: "#A8A29E"
  hairline-dark: "#262626"
typography:
  headline:
    fontFamily: "system-ui (SF Pro on macOS, Segoe UI on Windows)"
    fontSize: "24px"
    fontWeight: 600
  title:
    fontFamily: "system-ui (SF Pro on macOS, Segoe UI on Windows)"
    fontSize: "14px"
    fontWeight: 600
  body:
    fontFamily: "system-ui (SF Pro on macOS, Segoe UI on Windows)"
    fontSize: "14px"
    fontWeight: 400
  label:
    fontFamily: "system-ui (SF Pro on macOS, Segoe UI on Windows)"
    fontSize: "12px"
    fontWeight: 400
  numeric:
    fontFamily: "system-ui (SF Pro on macOS, Segoe UI on Windows)"
    fontSize: "14px"
    fontWeight: 400
    fontFeature: "\"tnum\" 1"
rounded:
  sm: "2px"
  md: "6px"
  full: "9999px"
spacing:
  "1": "4px"
  "2": "8px"
  "3": "12px"
  "4": "16px"
  "6": "24px"
  sidebar: "268px"
components:
  button-primary:
    backgroundColor: "{colors.ember}"
    textColor: "{colors.paper}"
    rounded: "{rounded.md}"
    typography: "{typography.body}"
  button-primary-hover:
    backgroundColor: "{colors.ember-hover}"
    textColor: "{colors.paper}"
  button-primary-active:
    backgroundColor: "{colors.ember-active}"
    textColor: "{colors.paper}"
  button-secondary:
    backgroundColor: "{colors.ash}"
    textColor: "{colors.char}"
    rounded: "{rounded.md}"
  button-danger-outline:
    textColor: "{colors.cinder-crimson}"
    rounded: "{rounded.md}"
  input:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.char}"
    rounded: "{rounded.md}"
  section:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.md}"
    padding: "12px"
  list-item-selected:
    textColor: "{colors.char}"
    rounded: "{rounded.md}"
---

# Design System: cuecut

## Overview

**Creative North Star: "The Cutting Room"**

cuecut is an editor's bench at the end of a session. The room is quiet and neutral: plain white (light) or near-black charcoal (dark) surfaces, hairline borders, the operating system's own type. In that quiet there is one hot blade, Ember, and it only appears where a decision is made: Process (once it can run), Done on the results screen, the selected project, the focus ring, the progress bar. Everything else stays out of the way so the designer's files, names and loudness readings carry the screen.

Controls are precise and quiet: small, dense, native-feeling. The app is used many times a day by people processing batches, so density and scanability beat expression, and numbers are set in tabular figures so columns of LUFS and dB line up digit for digit. Colour beyond Ember is reserved for meaning: Deep Teal says a file is on target, Amber Glow says it is off target or clipped, Cinder Crimson says something failed or will be destroyed.

The brand lives in exact details rather than decoration: the cuecut lockup at the top of the sidebar, a faded mark in the empty state, the app icon. The brand sheet's warm cream belongs to the icon, not the working surfaces.

**Key Characteristics:**
- Neutral, flat surfaces with hairline borders; no warm tints, no decorative gradients.
- One action colour (Ember), used sparingly and always for the decisive action.
- Status colours carry meaning only; they never decorate.
- System UI type at three sizes, tabular figures for every number.
- Native density: small buttons, 6px corners, 4px spacing grid.

## Colors

A neutral studio palette with one burning accent and three signal colours, each tuned per mode to pass WCAG AA.

### Primary
- **Ember** (#DB2A02): the cuecut red-orange, straight from the brand sheet, and the only action colour. The one filled button per screen (white text, 4.8:1), the selected project's border and 12% fill, the focus ring, text selection (30%), the progress bar, drag-and-drop highlights (row reorder and files dragged onto the Process section). Hover deepens to **Ember Hover** (#C72602), press to **Ember Active** (#B82302). The same Ember is used in light and dark mode.

### Secondary
- **Deep Teal** (#20615B light / #5FB3A8 dark): "On target" status icons and text on the results screen, and the tolerance band of the deviation meter (30%). The dark-mode value is lifted from the sheet's teal so it reads on charcoal.
- **Amber Glow** (#9A5800 light / #EE9525 dark): "Off target" and "Clipped" status, clipped-warning rows (15% tint behind amber text). Light mode deepens the sheet's amber for AA on white; dark mode uses the sheet's amber as is.

### Tertiary
- **Cinder Crimson** (#9F1239 light, hover #881337 / #FB7185 dark): failures, validation errors, destructive buttons, failed or unmatched rows (12% tint). It sits on the opposite side of red from Ember (blue above green, where Ember has green above blue) and differs in lightness, so an error never reads as an action.

### Neutral
- **Char** (#120F0E): brand near-black. All primary text in light mode; the app-icon tile.
- **Ash Cream** (#F8EAD3): the brand sheet's cream. App icon disc and the README's dark-mode lockup only. Never a UI surface.
- **Paper** (#FFFFFF) / **Charcoal** (#141212): main content background, light / dark.
- **Ash** (#F5F5F4) / **Soot** (#0E0C0C): sidebar background, light / dark. Also secondary-button fill in light mode.
- **Smoke** (#5E5956) / **Pale Smoke** (#A8A29E): secondary text: field labels, asset counts, help lines, table headers, the empty-state mark at 50%.
- **Bone** (#F5F3F1): primary text in dark mode.
- **Hairline** (#E5E5E5) / **Hairline Dark** (#262626): every border, divider, input stroke and table rule (gpui-component's stock neutrals, deliberately left untouched).

### Named Rules
**The One Blade Rule.** Ember is the only colour that means "do this", and each screen has at most one filled Ember button: the next decisive action. In the editor that is Process, and it only fills once it can run (a disabled filled button reads as a muddy enabled one); when the project has no assets yet, "Create N assets from checked markers" takes the blade instead. On the results screen it is Done. New and Save are secondary.

**The Signal-Only Rule.** Teal, amber and crimson appear only when they report a state (on target, warning, failure). They are never used for decoration, headers or brand moments.

**The Opposite-Red Rule.** Danger is crimson, never orange-red, and danger buttons are always outlined. A destructive control must never look like the primary action.

## Typography

**Display Font:** none. The cuecut wordmark is artwork (outlined from Poppins ExtraBold), not a UI typeface.
**Body Font:** the platform system UI font (SF Pro on macOS, Segoe UI on Windows), via gpui's `.SystemUIFont`.

**Character:** Native and unadorned, so cuecut feels like part of the operating system. Hierarchy comes from size and weight steps, not from a second family.

### Hierarchy
- **Headline** (600, 24px): the one-line result on the results screen ("3 files written, all on target"). One per screen at most.
- **Title** (600, 14px): section titles (Project, Assets, Process) and the sidebar's "Projects".
- **Body** (400, 14px): field values, table cells, list items, help text, button labels.
- **Label** (400, 12px, Smoke): field labels above inputs, asset counts, inline validation messages (in Cinder Crimson).
- **Numeric** (400, 14px, tabular figures): every LUFS, dB, length, marker time and index column. Numeric columns are right-aligned.

### Named Rules
**The Tabular Rule.** Any number a designer might compare across rows uses tabular figures and right alignment. Loudness values that jiggle between rows look untrustworthy.

**The No-Costume Rule.** No monospace, no display face, no all-caps labels in the UI. The wordmark is the only branded lettering.

## Layout

A fixed two-pane window: a 268px sidebar (lockup, Projects heading, New / Duplicate / Delete, project list) and a flexible content pane holding the project editor or the results screen. Content is a single column of bordered sections (Project, Assets, Process) stacked with 12-16px gaps; the results screen replaces the editor with a header (headline, output path, Show in Finder / Done) above a full-width table.

Spacing follows gpui's 4px grid: 4px inside tight groups (label to field), 8px between related controls, 12px section padding and gaps between fields, 16-24px between major blocks and around the results header. Tables use fixed widths for numeric columns (60-148px) and let the file or asset name column flex. The window is resizable; layouts flex horizontally and never reflow into a different structure.

## Elevation & Depth

Flat by default. Depth comes from tonal layering (sidebar one step off the content background) and 1px hairline borders, not shadows. The single shadow in the system (`shadow-lg`) lifts the drag ghost when an asset row is being reordered, because that element is literally picked up off the page.

### Named Rules
**The Picked-Up Rule.** A shadow means "this is in your hand". Only the drag ghost casts one; resting surfaces never do.

## Shapes

Gently rounded and consistent: 6px on every control and container (buttons, inputs, sections, list items, the drag ghost), 2px on the deviation meter's tolerance band, full circles only for the meter's reading dot. Borders are always 1px. The brand mark's slanted "///" geometry stays in the logo and icon; it is not echoed as UI ornament.

## Components

### Buttons
Precise and quiet: small size by default, label-only unless an icon clarifies (Show in Finder).
- **Shape:** gently rounded (6px).
- **Primary:** Ember fill, white label. One per screen (The One Blade Rule): Process once it can run, the prominent "Create N assets" offer when there are no assets, Done on results.
- **Hover / Active:** Ember Hover (#C72602), then Ember Active (#B82302). Focus shows the Ember ring.
- **Secondary:** Ash fill (light) with Char label; New, Save, Duplicate, Choose…, Add asset (with Plus icon), Use suggestion, Cancel during a run, and Process while it can't run yet.
- **Ghost:** no fill until hover; low-emphasis actions: Check all, Uncheck all, Paste list, Choose both…, Keyboard shortcuts, the offer's Cancel, the smaller "Add assets from checked markers…" link and the results order toggle.
- **Outline (neutral):** Show in Finder / Show in Explorer, the same on the editor and the results screen.
- **Danger:** always outlined: Cinder Crimson border and label, no fill. Delete… in the sidebar, Remove in the asset table.
- **Disabled:** stock gpui-component disabled treatment (dimmed fill and label), e.g. Process before files are chosen.

### Cards / Containers (sections)
- **Corner Style:** 6px.
- **Background:** the content background (Paper / Charcoal); no fill change.
- **Shadow Strategy:** none (see Elevation & Depth).
- **Border:** 1px Hairline.
- **Internal Padding:** 12px, with a 14px semibold title and 8px between children.

### Inputs / Fields
- **Style:** 1px Hairline stroke, background fill, 6px corners, body-size text. Label (12px, Smoke) sits 4px above.
- **Focus:** Ember focus ring; caret in the foreground colour.
- **Error:** a 12px Cinder Crimson message directly under the field; invalid asset rows get a faint crimson wash (8%).

### Navigation (sidebar project list)
- **Style:** list of rows, each a project name (body) over its asset count (12px, Smoke), 6px corners.
- **Selected:** Ember border plus 12% Ember fill; text stays the foreground colour.
- **Keyboard cursor:** a 2px foreground-colour ring, deliberately not Ember, so focus and selection never look alike.
- **Hover:** stock list hover fill. Fully keyboard navigable: Up / Down move, Enter or Space opens.

### Marker list
One tab stop: ↑ / ↓ move a 1px Ember cursor ring through the rows (kept scrolled into view), Space or Enter checks. Checkboxes are not separate tab stops. Unchecked rows recede to Smoke (never below AA); checked rows are foreground and medium weight, with the asset prefix always in Smoke. Pair badges: In filled secondary, Out outlined secondary, problems outlined Cinder Crimson.

### Asset table
Rows of drag handle, tabular index, name input, LUFS input and outlined Remove. Add asset (⌘⇧N) focuses the new row's name; Paste list adds one asset per clipboard line. While dragging, the source row fades to 40% and an Ember-bordered ghost (popover fill, shadow) follows the cursor; drop targets highlight in Ember.

### Deviation meter (signature component)
A 72 × 12px instrument in the results table: a 1px Hairline track spanning target ±3 LU, a Deep Teal tolerance band (±0.5 LU, 30%, 2px corners), a 1px Smoke tick at the target, and an 8px status-coloured dot ringed in the background colour at the measured deviation. Readings beyond ±3 LU sit at the edge. It is the system's one bespoke visual, and it exists to make "how far off" readable at a glance.

### Status label
Lucide icon (circle-check, circle-alert, triangle-alert, circle-x) plus a word, both in the status colour: "On target" (Deep Teal), "Off target" / "Clipped" (Amber Glow), "Failed" (Cinder Crimson). The results header summarises the same statuses as counts.

### Results headline
The outcome is part of the headline, never left to the smaller counts line: "12 files written · all on target" (verdict in Deep Teal) or "200 files written · 40 need attention" (Amber Glow, or Cinder Crimson if any failed). The count stays in the foreground colour; only the verdict carries status colour. Problem rows are listed first by default, with a ghost toggle back to asset order.

## Do's and Don'ts

### Do:
- **Do** give each screen at most one filled Ember button, and make it the next decisive action (Process once it can run, Done on results).
- **Do** set every comparable number in tabular figures, right-aligned (the `widgets::tabular` helper).
- **Do** take colours from `crates/app/src/theme.rs` (`LIGHT` / `DARK` palettes) and keep the contrast tests passing (≥4.5:1 for text, including text on tinted rows).
- **Do** report status with icon plus word plus colour, never colour alone.
- **Do** keep surfaces neutral and flat: 1px Hairline borders, 6px corners.
- **Do** regenerate brand artwork from `scripts/brand-mark.swift` and `scripts/wordmark.py` rather than editing the SVGs.

### Don't:
- **Don't** fill a danger button. Destructive actions are always Cinder Crimson outlines.
- **Don't** use orange-red for errors or crimson for actions; the two reds stay on opposite sides.
- **Don't** tint working surfaces cream or beige; Ash Cream is for the app icon only.
- **Don't** add shadows to resting surfaces; only the drag ghost is lifted.
- **Don't** introduce a display or monospace typeface in the UI, or set labels in all caps.
- **Don't** use teal, amber or crimson decoratively, or for confirmations that aren't loudness status ("Saved." and a valid marker selection are plain text).
- **Don't** add a big brand moment (oversized mark, tagline banner, "///" ornaments) to working screens; the brand stays in the sidebar lockup, the faded empty-state mark and the icon.
- **Don't** use any Riot Games names, colours, logos or other IP.
