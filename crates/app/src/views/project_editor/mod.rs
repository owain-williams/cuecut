//! Editor for one project: details form, ordered asset table, marker picker + MIDI
//! preview and Process.
//!
//! Edits go straight through the `Project` aggregate's methods, so every domain rule
//! (valid names, unique asset names, LUFS range) is enforced by the domain and its
//! `DomainError` is shown inline next to the field that caused it.
mod asset_table;
mod form;
mod marker_picker;
mod process_panel;
mod results_screen;

use crate::{
    actions::CancelProcess,
    services::Services,
    state::{
        asset_list::parse_asset_list,
        format, paths,
        preview::{MarkerPicker, MarkerPreview},
        process::{overwrite_warning, RunStatus},
    },
    views::prompts::{self, Choice},
};
use domain::{AssetId, AssetName, AssetPrefix, Lufs, Project, ProjectName};
use futures::StreamExt;
use gpui::{
    div, prelude::*, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, PathPromptOptions,
    PromptLevel, ScrollHandle, Subscription, Task, Window,
};
use gpui_component::{
    input::{InputEvent, InputState},
    v_flex,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

gpui::actions!(process_results, [CloseResults]);
gpui::actions!(project_editor, [AddAsset]);

/// Key context of the results screen shown after processing.
const RESULTS_CONTEXT: &str = "ProcessResults";
/// Key context of the whole editor (focus anywhere inside it).
const EDITOR_CONTEXT: &str = "ProjectEditor";

pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        gpui::KeyBinding::new("escape", CloseResults, Some(RESULTS_CONTEXT)),
        // Text fields keep Esc for themselves (their context is more specific).
        gpui::KeyBinding::new("escape", CancelProcess, Some(EDITOR_CONTEXT)),
        gpui::KeyBinding::new("secondary-shift-n", AddAsset, Some(EDITOR_CONTEXT)),
    ]);
    asset_table::bind_keys(cx);
    marker_picker::bind_keys(cx);
}

/// Most skipped lines spelled out after a paste before "and N more".
const PASTE_ERRORS_SHOWN: usize = 3;

/// Default target for newly added assets.
const DEFAULT_TARGET_LUFS: f64 = -14.0;

pub enum EditorEvent {
    Saved,
}

/// Inputs and inline errors for one asset row. Keyed by `AssetId` so rows keep their
/// (possibly invalid, still-being-typed) text across reorders.
pub(super) struct AssetRow {
    id: AssetId,
    name: Entity<InputState>,
    lufs: Entity<InputState>,
    name_error: Option<String>,
    lufs_error: Option<String>,
    _subs: [Subscription; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PickTarget {
    OutputDir,
    Midi,
    Wav,
}

pub struct ProjectEditor {
    services: Services,
    project: Project,
    dirty: bool,
    status: Option<Result<String, String>>,

    name_input: Entity<InputState>,
    prefix_input: Entity<InputState>,
    name_error: Option<String>,
    prefix_error: Option<String>,
    rows: Vec<AssetRow>,
    table_error: Option<String>,
    /// Row reorder in progress: the dragged asset and the insertion slot
    /// (`0..=rows.len()`) under the cursor. Ignored once no drag is active.
    reorder: Option<(AssetId, usize)>,

    midi_path: Option<PathBuf>,
    wav_path: Option<PathBuf>,
    /// Inline error for a picked file with the wrong extension.
    pick_error: Option<(PickTarget, String)>,
    /// The overwrite confirmation is showing.
    confirming_overwrite: bool,
    /// Markers of the loaded MIDI and which of them the user checked (session only).
    preview: Option<MarkerPreview>,
    preview_loading: bool,
    /// The secondary "add assets from checked markers" offer is expanded.
    create_offer_open: bool,
    /// Why creating assets from the selection failed.
    create_error: Option<String>,
    run: RunStatus,
    /// The results screen for a finished run is showing (instead of the editor).
    results_open: bool,
    /// Focus moves here when the results screen opens, so Esc closes it.
    results_focus: FocusHandle,
    focus_results: bool,
    /// The results table lists off-target, clipped and failed files first.
    results_problems_first: bool,

    /// Root of the editor; focus returns here when the results screen closes.
    focus: FocusHandle,
    focus_root: bool,
    /// Set to stop a running process before its next file.
    cancel: Option<Arc<AtomicBool>>,
    /// A dropped or chosen file that is neither MIDI nor WAV.
    drop_error: Option<String>,
    /// Outcome of the last "Paste list" (shown under the asset table).
    table_notice: Option<String>,
    /// Keyboard cursor in the marker list (row index) and its scroll position.
    marker_focus: FocusHandle,
    /// Whether the marker list had focus at the start of this frame.
    marker_list_focused: bool,
    marker_cursor: Option<usize>,
    marker_scroll: ScrollHandle,

    _subs: Vec<Subscription>,
    _preview_task: Option<Task<()>>,
    _process_task: Option<Task<()>>,
}

impl EventEmitter<EditorEvent> for ProjectEditor {}

impl ProjectEditor {
    pub fn new(
        services: Services,
        project: Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Project name")
                .default_value(project.name().as_str().to_string())
        });
        let prefix_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("e.g. VO_Guide (optional)")
                .default_value(project.asset_prefix().as_str().to_string())
        });
        let subs = vec![
            cx.subscribe_in(
                &name_input,
                window,
                |this, input, ev: &InputEvent, _, cx| {
                    if let InputEvent::Change = ev {
                        let text = input.read(cx).value();
                        this.name_error = match ProjectName::new(text.as_str()) {
                            Ok(n) => {
                                this.project.rename(n);
                                this.mark_dirty();
                                None
                            }
                            Err(e) => Some(e.to_string()),
                        };
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &prefix_input,
                window,
                |this, input, ev: &InputEvent, _, cx| {
                    if let InputEvent::Change = ev {
                        let text = input.read(cx).value();
                        this.prefix_error = match AssetPrefix::new(text.as_str()) {
                            Ok(p) => {
                                this.project.set_asset_prefix(p);
                                this.mark_dirty();
                                None
                            }
                            Err(e) => Some(e.to_string()),
                        };
                        cx.notify();
                    }
                },
            ),
        ];

        let mut this = Self {
            services,
            project,
            dirty: false,
            status: None,
            name_input,
            prefix_input,
            name_error: None,
            prefix_error: None,
            rows: Vec::new(),
            table_error: None,
            reorder: None,
            midi_path: None,
            wav_path: None,
            pick_error: None,
            confirming_overwrite: false,
            preview: None,
            preview_loading: false,
            create_offer_open: false,
            create_error: None,
            run: RunStatus::Idle,
            results_open: false,
            results_focus: cx.focus_handle(),
            focus_results: false,
            results_problems_first: true,
            focus: cx.focus_handle(),
            focus_root: false,
            cancel: None,
            drop_error: None,
            table_notice: None,
            marker_focus: cx.focus_handle().tab_stop(true),
            marker_list_focused: false,
            marker_cursor: None,
            marker_scroll: ScrollHandle::new(),
            _subs: subs,
            _preview_task: None,
            _process_task: None,
        };
        this.sync_rows(window, cx);
        this
    }

    /// Edits not yet saved to the project file.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn project_name(&self) -> String {
        self.project.name().as_str().to_string()
    }

    /// Put the text cursor in the project name (after New / Duplicate).
    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name_input.update(cx, |s, cx| s.focus(window, cx));
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.status = None;
    }

    fn has_errors(&self) -> bool {
        self.name_error.is_some()
            || self.prefix_error.is_some()
            || self.rows.iter().any(|r| {
                r.name_error.is_some() || (r.lufs_error.is_some() && self.normalises(r.id))
            })
    }

    /// Whether the asset's loudness gain is on. A target typed into a field whose gain
    /// is off is not used, so its error must not block Save or Process.
    fn normalises(&self, id: AssetId) -> bool {
        self.project
            .assets()
            .iter()
            .find(|a| a.id == id)
            .is_none_or(|a| a.normalise)
    }

    // ---- asset rows -------------------------------------------------------------

    /// Make `rows` mirror `project.assets()` order, reusing existing rows by id.
    fn sync_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut old: Vec<AssetRow> = std::mem::take(&mut self.rows);
        let assets: Vec<_> = self.project.assets().to_vec();
        self.rows = assets
            .iter()
            .map(|a| match old.iter().position(|r| r.id == a.id) {
                Some(i) => old.swap_remove(i),
                None => self.new_row(a.id, a.name.as_str(), a.target_lufs.value(), window, cx),
            })
            .collect();
    }

    fn new_row(
        &self,
        id: AssetId,
        name: &str,
        lufs: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AssetRow {
        let name_input = cx.new(|cx| InputState::new(window, cx).default_value(name.to_string()));
        let lufs_input = cx.new(|cx| InputState::new(window, cx).default_value(format!("{lufs}")));
        let name_sub = cx.subscribe_in(
            &name_input,
            window,
            move |this, input, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    let text = input.read(cx).value();
                    let result = AssetName::new(text.as_str())
                        .and_then(|n| this.project.rename_asset(id, n));
                    this.set_row_error(
                        id,
                        |r| &mut r.name_error,
                        result.err().map(|e| e.to_string()),
                    );
                    cx.notify();
                }
            },
        );
        let lufs_sub = cx.subscribe_in(
            &lufs_input,
            window,
            move |this, input, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    let text = input.read(cx).value();
                    let result = format::parse_number(&text).and_then(|v| {
                        Lufs::new(v)
                            .and_then(|l| this.project.set_asset_target(id, l))
                            .map_err(|e| e.to_string())
                    });
                    this.set_row_error(id, |r| &mut r.lufs_error, result.err());
                    cx.notify();
                }
            },
        );
        AssetRow {
            id,
            name: name_input,
            lufs: lufs_input,
            name_error: None,
            lufs_error: None,
            _subs: [name_sub, lufs_sub],
        }
    }

    fn set_row_error(
        &mut self,
        id: AssetId,
        field: impl Fn(&mut AssetRow) -> &mut Option<String>,
        error: Option<String>,
    ) {
        if error.is_none() {
            self.mark_dirty();
        }
        if let Some(row) = self.rows.iter_mut().find(|r| r.id == id) {
            *field(row) = error;
        }
    }

    fn add_asset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = Lufs::new(DEFAULT_TARGET_LUFS).expect("default target is in range");
        // Pick the first free placeholder name; uniqueness itself is checked by the aggregate.
        let n = self.project.assets().len();
        let result = (n + 1..n + 1000)
            .map(|i| AssetName::new(format!("asset_{i:02}")).expect("placeholder name is valid"))
            .find_map(|name| self.project.add_asset(name, target).ok());
        self.table_error = match result {
            Some(_) => None,
            None => Some(
                "Could not add an asset: the names asset_01 to asset_999 are all taken. Rename some assets first."
                    .into(),
            ),
        };
        self.table_notice = None;
        self.after_structure_change(window, cx);
        // Ready to type the real name straight away.
        if let Some(row) = self.rows.last() {
            row.name.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    /// Append one asset per clipboard line (`name`, or `name<Tab>LUFS`).
    fn paste_assets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .unwrap_or_default();
        let items = parse_asset_list(&text);
        if items.is_empty() {
            self.table_notice = None;
            self.table_error = Some(
                "The clipboard has no asset names. Copy one name per line (optionally a tab and a target LUFS), then paste again."
                    .into(),
            );
            cx.notify();
            return;
        }
        let mut added = 0;
        let mut skipped = Vec::new();
        for item in items {
            let target = item.target.unwrap_or(DEFAULT_TARGET_LUFS);
            let result = AssetName::new(item.name.as_str())
                .and_then(|n| Lufs::new(target).and_then(|l| self.project.add_asset(n, l)));
            match result {
                Ok(_) => added += 1,
                Err(e) => skipped.push(format!("line {}: {e}", item.line)),
            }
        }
        self.table_notice = (added > 0).then(|| {
            format!(
                "Added {added} asset{} from the clipboard.",
                if added == 1 { "" } else { "s" }
            )
        });
        self.table_error = (!skipped.is_empty()).then(|| {
            let more = skipped.len().saturating_sub(PASTE_ERRORS_SHOWN);
            let mut msg = format!(
                "Skipped {} line{}. ",
                skipped.len(),
                if skipped.len() == 1 { "" } else { "s" }
            );
            msg.push_str(&skipped[..skipped.len().min(PASTE_ERRORS_SHOWN)].join(" "));
            if more > 0 {
                msg.push_str(&format!(" …and {more} more."));
            }
            msg
        });
        self.after_structure_change(window, cx);
    }

    /// Turn loudness normalisation on or off for one asset. The target is kept.
    fn set_asset_normalise(&mut self, id: AssetId, on: bool, cx: &mut Context<Self>) {
        self.table_error = self
            .project
            .set_asset_normalise(id, on)
            .err()
            .map(|e| e.to_string());
        self.mark_dirty();
        cx.notify();
    }

    /// Select all / Deselect all for loudness normalisation.
    fn set_all_normalise(&mut self, on: bool, cx: &mut Context<Self>) {
        self.project.set_all_normalise(on);
        self.mark_dirty();
        cx.notify();
    }

    fn remove_asset(&mut self, id: AssetId, window: &mut Window, cx: &mut Context<Self>) {
        self.table_notice = None;
        self.table_error = self.project.remove_asset(id).err().map(|e| e.to_string());
        self.after_structure_change(window, cx);
    }

    fn move_asset(
        &mut self,
        id: AssetId,
        to_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_error = self
            .project
            .move_asset(id, to_index)
            .err()
            .map(|e| e.to_string());
        self.after_structure_change(window, cx);
    }

    fn after_structure_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_dirty();
        self.sync_rows(window, cx);
        cx.notify();
    }

    // ---- save -------------------------------------------------------------------

    /// Save the project. Returns whether it was saved; on failure the reason is
    /// shown next to the Save button.
    pub fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let saved = if self.has_errors() {
            self.status = Some(Err("Fix the highlighted fields before saving.".into()));
            false
        } else {
            match self.services.projects.save(&self.project) {
                Ok(()) => {
                    self.dirty = false;
                    self.status = Some(Ok("Saved.".into()));
                    cx.emit(EditorEvent::Saved);
                    true
                }
                Err(e) => {
                    self.status = Some(Err(format!(
                        "Could not save: {e}. Check that the projects folder is writable, then save again."
                    )));
                    false
                }
            }
        };
        cx.notify();
        saved
    }

    // ---- file pickers -------------------------------------------------------------

    fn pick(&mut self, target: PickTarget, cx: &mut Context<Self>) {
        let (prompt, directories) = match target {
            PickTarget::OutputDir => ("Choose output folder", true),
            PickTarget::Midi => ("Choose MIDI file", false),
            PickTarget::Wav => ("Choose WAV file", false),
        };
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| {
                // The native dialogs have no type filter in GPUI; check afterwards.
                let wrong_type = match target {
                    PickTarget::OutputDir => None,
                    PickTarget::Midi => (!paths::has_extension(&path, &paths::MIDI_EXTENSIONS))
                        .then_some("Choose a MIDI file (.mid or .midi)."),
                    PickTarget::Wav => (!paths::has_extension(&path, &paths::WAV_EXTENSIONS))
                        .then_some("Choose a WAV file (.wav or .wave)."),
                };
                if let Some(msg) = wrong_type {
                    let name = paths::PathDisplay::new(&path).name;
                    this.pick_error = Some((target, format!("\"{name}\" is not supported. {msg}")));
                    cx.notify();
                    return;
                }
                this.apply_path(target, path, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Use `path` for `target` (already checked to be the right kind of file).
    fn apply_path(&mut self, target: PickTarget, path: PathBuf, cx: &mut Context<Self>) {
        if self.pick_error.as_ref().is_some_and(|(t, _)| *t == target) {
            self.pick_error = None;
        }
        match target {
            PickTarget::OutputDir => {
                self.project.set_output_dir(path);
                self.mark_dirty();
            }
            PickTarget::Midi => {
                self.midi_path = Some(path);
                self.load_preview(cx);
            }
            PickTarget::Wav => self.wav_path = Some(path),
        }
        cx.notify();
    }

    /// Dropped or multi-chosen files: `.mid`/`.midi` become the MIDI, `.wav`/`.wave`
    /// the WAV. Anything else is named in an error and ignored.
    fn accept_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.run.is_running() {
            return;
        }
        let mut rejected = Vec::new();
        for path in paths {
            if paths::has_extension(&path, &paths::MIDI_EXTENSIONS) {
                self.apply_path(PickTarget::Midi, path, cx);
            } else if paths::has_extension(&path, &paths::WAV_EXTENSIONS) {
                self.apply_path(PickTarget::Wav, path, cx);
            } else {
                rejected.push(format!("\"{}\"", paths::PathDisplay::new(&path).name));
            }
        }
        self.drop_error = (!rejected.is_empty()).then(|| {
            format!(
                "{} {} not a MIDI or WAV file. Use .mid or .midi for markers and .wav for audio.",
                rejected.join(", "),
                if rejected.len() == 1 { "is" } else { "are" }
            )
        });
        cx.notify();
    }

    /// ⌘O / Ctrl+O: one dialog for both inputs; files are sorted by extension.
    pub fn choose_inputs(&mut self, cx: &mut Context<Self>) {
        if self.run.is_running() || self.results_open {
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Choose MIDI and WAV".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            this.update(cx, |this, cx| this.accept_paths(paths, cx))
                .ok();
        })
        .detach();
    }

    /// Read markers off the UI thread, then pre-check the best guess. This is the
    /// only place (besides "Use suggestion") that replaces the user's checks.
    fn load_preview(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.midi_path.clone() else {
            return;
        };
        let markers = self.services.markers.clone();
        let job = cx
            .background_executor()
            .spawn(async move { markers.read_markers(&path).map_err(|e| e.to_string()) });
        self.preview_loading = true;
        self._preview_task = Some(cx.spawn(async move |this, cx| {
            let result = job.await;
            this.update(cx, |this, cx| {
                this.preview = Some(MarkerPreview::from_markers(
                    result,
                    this.project.asset_prefix(),
                    this.project.assets(),
                ));
                this.preview_loading = false;
                this.marker_cursor = None;
                this.create_offer_open = false;
                this.create_error = None;
                cx.notify();
            })
            .ok();
        }));
    }

    // ---- marker selection --------------------------------------------------------

    fn picker_mut(&mut self) -> Option<&mut MarkerPicker> {
        self.preview.as_mut().and_then(MarkerPreview::picker_mut)
    }

    fn edit_selection(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut MarkerPicker)) {
        if self.run.is_running() {
            return;
        }
        if let Some(p) = self.picker_mut() {
            f(p);
            self.create_error = None;
            cx.notify();
        }
    }

    fn toggle_marker(&mut self, index: usize, cx: &mut Context<Self>) {
        self.marker_cursor = Some(index);
        self.edit_selection(cx, |p| p.toggle(index));
    }

    /// ↑ / ↓ in the marker list: move the keyboard cursor and keep it in view.
    fn move_marker_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self
            .preview
            .as_ref()
            .and_then(MarkerPreview::picker)
            .map_or(0, |p| p.selection.len());
        if len == 0 {
            return;
        }
        let next = match self.marker_cursor {
            None => 0,
            Some(i) => i.saturating_add_signed(delta).min(len - 1),
        };
        self.marker_cursor = Some(next);
        self.marker_scroll.scroll_to_item(next);
        cx.notify();
    }

    /// Space / Enter in the marker list: check or uncheck the cursor row.
    fn toggle_cursor_marker(&mut self, cx: &mut Context<Self>) {
        match self.marker_cursor {
            Some(i) => self.toggle_marker(i, cx),
            None => self.move_marker_cursor(0, cx),
        }
    }

    fn use_suggestion(&mut self, cx: &mut Context<Self>) {
        let prefix = self.project.asset_prefix().clone();
        let assets = self.project.assets().to_vec();
        self.edit_selection(cx, |p| p.use_suggestion(&prefix, &assets));
    }

    /// Append asset definitions named from the checked pairs and save the project.
    fn create_assets_from_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_errors() {
            self.create_error = Some("Fix the highlighted project fields first.".into());
            cx.notify();
            return;
        }
        let Some(picker) = self.preview.as_ref().and_then(MarkerPreview::picker) else {
            return;
        };
        let target = Lufs::new(DEFAULT_TARGET_LUFS).expect("default target is in range");
        match self.services.projects.add_assets_from_selection(
            &mut self.project,
            &picker.selection,
            target,
        ) {
            Ok(ids) => {
                let n = ids.len();
                self.create_error = None;
                self.create_offer_open = false;
                self.dirty = false;
                self.status = Some(Ok(format!(
                    "Created {n} asset{} from the checked markers and saved.",
                    if n == 1 { "" } else { "s" }
                )));
                self.sync_rows(window, cx);
                cx.emit(EditorEvent::Saved);
            }
            Err(e) => {
                self.create_error = Some(format!(
                    "Could not create assets: {e}. Fix the marker labels or the project fields, then try again."
                ))
            }
        }
        cx.notify();
    }

    // ---- process ----------------------------------------------------------------

    /// Why the loaded markers cannot be processed yet (`None` when they can, or when
    /// no MIDI is loaded — the file pickers explain that).
    fn selection_blocker(&self) -> Option<String> {
        if self.preview_loading {
            return Some("Reading markers…".into());
        }
        match &self.preview {
            None => None,
            Some(MarkerPreview::Error(_)) => Some("Choose a MIDI file that can be read.".into()),
            Some(MarkerPreview::Loaded(p)) => p.process_blocker(self.project.assets().len()),
        }
    }

    fn can_process(&self) -> bool {
        self.midi_path.is_some()
            && self.wav_path.is_some()
            && matches!(self.preview, Some(MarkerPreview::Loaded(_)))
            && self.selection_blocker().is_none()
            && !self.run.is_running()
            && !self.confirming_overwrite
            && !self.has_errors()
    }

    /// Process, after confirming that existing output files may be replaced.
    pub fn process(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_process() {
            return;
        }
        let existing = self.services.process.existing_outputs(&self.project);
        if existing.is_empty() {
            self.start_process(cx);
            return;
        }
        let (title, detail) = overwrite_warning(&existing, self.project.output_dir());
        self.confirming_overwrite = true;
        let answer = prompts::ask(
            window,
            cx,
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &["Replace"],
        );
        cx.spawn(async move |this, cx| {
            let choice = answer.await;
            this.update(cx, |this, cx| {
                this.confirming_overwrite = false;
                if choice == Choice::Other(0) {
                    this.start_process(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn start_process(&mut self, cx: &mut Context<Self>) {
        let Some(wav) = self.wav_path.clone() else {
            return;
        };
        if !self.can_process() {
            return;
        }
        // Slice exactly what the user checked (and what the preview shows).
        let Some(markers) = self
            .preview
            .as_ref()
            .and_then(MarkerPreview::picker)
            .map(|p| p.selection.clone())
        else {
            return;
        };
        let use_case = self.services.process.clone();
        let project = self.project.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let job = cx.background_executor().spawn(async move {
            use_case
                .execute_cancellable(
                    &project,
                    &markers,
                    &wav,
                    &mut |p| {
                        let _ = tx.unbounded_send(p);
                    },
                    &cancel,
                )
                .map_err(|e| e.to_string())
        });
        self.run = RunStatus::Running(None);
        self.results_open = false;
        self._process_task = Some(cx.spawn(async move |this, cx| {
            // The channel closes when `execute` returns and drops the sender.
            while let Some(p) = rx.next().await {
                let alive = this.update(cx, |this, cx| {
                    this.run = RunStatus::Running(Some(p));
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
            let result = job.await;
            this.update(cx, |this, cx| {
                this.cancel = None;
                this.run = match result {
                    Ok(report) => {
                        this.open_results(cx);
                        RunStatus::Finished(report)
                    }
                    Err(e) => RunStatus::Aborted(e),
                };
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Show the results screen for the last finished run.
    fn open_results(&mut self, cx: &mut Context<Self>) {
        self.results_open = true;
        self.focus_results = true;
        cx.notify();
    }

    fn close_results(&mut self, cx: &mut Context<Self>) {
        self.results_open = false;
        // Focus would otherwise be left on the closed screen, with nowhere to go.
        self.focus_root = true;
        cx.notify();
    }

    /// Stop a running process before its next file (⌘. / Ctrl+. / Esc / Cancel).
    /// Files already written are kept and listed on the results screen.
    pub fn cancel_process(&mut self, cx: &mut Context<Self>) {
        if let (true, Some(flag)) = (self.run.is_running(), &self.cancel) {
            flag.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    fn cancelling(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|f| f.load(Ordering::Relaxed))
    }
}

impl Render for ProjectEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let (true, RunStatus::Finished(report)) = (self.results_open, &self.run) {
            if std::mem::take(&mut self.focus_results) {
                window.focus(&self.results_focus);
                // The sidebar painted earlier this frame; repaint so its focus ring clears.
                window.refresh();
            }
            return self.render_results(report, cx);
        }
        if std::mem::take(&mut self.focus_root) {
            window.focus(&self.focus);
            window.refresh();
        }
        self.marker_list_focused = self.marker_focus.is_focused(window);
        div()
            .id("project-editor")
            .key_context(EDITOR_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &AddAsset, window, cx| this.add_asset(window, cx)))
            // Drop a MIDI and/or WAV anywhere in the editor.
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.accept_paths(paths.paths().to_vec(), cx)
            }))
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .p_4()
                    .gap_4()
                    .child(self.render_form(cx))
                    .child(self.render_asset_table(cx))
                    .child(self.render_process_panel(cx)),
            )
            .into_any_element()
    }
}
