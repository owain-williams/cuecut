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
    services::Services,
    state::{
        format, paths,
        preview::{MarkerPicker, MarkerPreview},
        process::{overwrite_warning, RunStatus},
    },
    views::prompts::{self, Choice},
};
use domain::{AssetId, AssetName, AssetPrefix, Lufs, Project, ProjectName};
use futures::StreamExt;
use gpui::{
    div, prelude::*, Context, Entity, EventEmitter, FocusHandle, PathPromptOptions, PromptLevel,
    Subscription, Task, Window,
};
use gpui_component::{
    input::{InputEvent, InputState},
    v_flex,
};
use std::path::PathBuf;

gpui::actions!(process_results, [CloseResults]);

/// Key context of the results screen shown after processing.
const RESULTS_CONTEXT: &str = "ProcessResults";

pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([gpui::KeyBinding::new(
        "escape",
        CloseResults,
        Some(RESULTS_CONTEXT),
    )]);
    asset_table::bind_keys(cx);
}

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
    /// The secondary "add assets from selected markers" offer is expanded.
    create_offer_open: bool,
    /// Why creating assets from the selection failed.
    create_error: Option<String>,
    run: RunStatus,
    /// The results screen for a finished run is showing (instead of the editor).
    results_open: bool,
    /// Focus moves here when the results screen opens, so Esc closes it.
    results_focus: FocusHandle,
    focus_results: bool,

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
                .placeholder("e.g. VO_Ahri (optional)")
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

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.status = None;
    }

    fn has_errors(&self) -> bool {
        self.name_error.is_some()
            || self.prefix_error.is_some()
            || self
                .rows
                .iter()
                .any(|r| r.name_error.is_some() || r.lufs_error.is_some())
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
            None => Some("Could not find a free asset name".into()),
        };
        self.after_structure_change(window, cx);
    }

    fn remove_asset(&mut self, id: AssetId, window: &mut Window, cx: &mut Context<Self>) {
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
                    self.status = Some(Err(format!("Save failed: {e}")));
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
                if this.pick_error.as_ref().is_some_and(|(t, _)| *t == target) {
                    this.pick_error = None;
                }
                match target {
                    PickTarget::OutputDir => {
                        this.project.set_output_dir(path);
                        this.mark_dirty();
                    }
                    PickTarget::Midi => {
                        this.midi_path = Some(path);
                        this.load_preview(cx);
                    }
                    PickTarget::Wav => this.wav_path = Some(path),
                }
                cx.notify();
            })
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
        self.edit_selection(cx, |p| p.toggle(index));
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
                    "Created {n} asset{} from the selected markers and saved.",
                    if n == 1 { "" } else { "s" }
                )));
                self.sync_rows(window, cx);
                cx.emit(EditorEvent::Saved);
            }
            Err(e) => self.create_error = Some(format!("Could not create assets: {e}")),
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
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let job = cx.background_executor().spawn(async move {
            use_case
                .execute(&project, &markers, &wav, &mut |p| {
                    let _ = tx.unbounded_send(p);
                })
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
        cx.notify();
    }
}

impl Render for ProjectEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let (true, RunStatus::Finished(report)) = (self.results_open, &self.run) {
            if std::mem::take(&mut self.focus_results) {
                window.focus(&self.results_focus);
            }
            return self.render_results(report, cx);
        }
        div()
            .id("project-editor")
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
