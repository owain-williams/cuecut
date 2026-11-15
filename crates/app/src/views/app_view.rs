//! Top-level window content: project list sidebar + editor for the selected project.
use crate::{
    actions::{APP_NAME, TAGLINE},
    assets,
    services::Services,
    state::naming::unique_name,
    theme,
};
use application::ProjectSummary;
use domain::ProjectId;
use gpui::{
    actions, div, prelude::*, px, svg, Context, Entity, FocusHandle, KeyBinding, PromptLevel,
    Subscription, Window,
};
use gpui_component::{h_flex, v_flex, ActiveTheme};

use super::{
    project_editor::{EditorEvent, ProjectEditor},
    prompts::{self, Choice},
    widgets,
};

actions!(project_list, [SelectPrev, SelectNext, OpenSelected]);

/// Key context of the focusable project list in the sidebar.
#[cfg(target_os = "macos")]
const NEW_KEY: &str = "⌘N";
#[cfg(not(target_os = "macos"))]
const NEW_KEY: &str = "Ctrl+N";

pub(super) const PROJECT_LIST_CONTEXT: &str = "ProjectList";

/// Default name for new projects ("New project", "New project 2", ...).
const NEW_PROJECT_NAME: &str = "New project";

pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrev, Some(PROJECT_LIST_CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(PROJECT_LIST_CONTEXT)),
        KeyBinding::new("enter", OpenSelected, Some(PROJECT_LIST_CONTEXT)),
        KeyBinding::new("space", OpenSelected, Some(PROJECT_LIST_CONTEXT)),
    ]);
}

type Continuation = Box<dyn FnOnce(&mut AppView, &mut Window, &mut Context<AppView>)>;

pub struct AppView {
    pub(super) services: Services,
    pub(super) projects: Vec<ProjectSummary>,
    pub(super) selected: Option<ProjectId>,
    pub(super) error: Option<String>,
    /// Keyboard cursor in the project list (row index); `None` follows the selection.
    pub(super) cursor: Option<usize>,
    pub(super) list_focus: FocusHandle,
    editor: Option<Entity<ProjectEditor>>,
    /// A native prompt is showing; further prompting requests are ignored.
    prompt_open: bool,
    _editor_subs: Vec<Subscription>,
    _subs: Vec<Subscription>,
}

impl AppView {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Follow the OS light/dark appearance live.
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            theme::sync(window, cx);
        });
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| this.should_close_window(window, cx))
                .unwrap_or(true)
        });

        let mut this = Self {
            services,
            projects: Vec::new(),
            selected: None,
            error: None,
            cursor: None,
            list_focus: cx.focus_handle().tab_stop(true),
            editor: None,
            prompt_open: false,
            _editor_subs: Vec::new(),
            _subs: vec![appearance],
        };
        this.refresh_list();
        if let Some(first) = this.projects.first().map(|p| p.id) {
            this.load(first, window, cx);
        }
        window.focus(&this.list_focus);
        this
    }

    fn refresh_list(&mut self) {
        match self.services.projects.list() {
            Ok(list) => self.projects = list,
            Err(e) => {
                self.error = Some(format!(
                    "Could not list projects: {e}. Check that the projects folder exists and can be read."
                ))
            }
        }
        if self.cursor.is_some_and(|c| c >= self.projects.len()) {
            self.cursor = None;
        }
    }

    fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.editor.as_ref().is_some_and(|e| e.read(cx).is_dirty())
    }

    /// Save the open editor. Returns false (and the editor shows why) on failure.
    fn save_editor(&mut self, cx: &mut Context<Self>) -> bool {
        match &self.editor {
            Some(editor) => editor.update(cx, |e, cx| e.save(cx)),
            None => true,
        }
    }

    /// Run `then` now if there are no unsaved edits; otherwise ask
    /// Save / Don't Save / Cancel first (Cancel is the default).
    fn confirm_unsaved(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if !self.is_dirty(cx) {
            then(self, window, cx);
            return;
        }
        if self.prompt_open {
            return;
        }
        let name = self
            .editor
            .as_ref()
            .map(|e| e.read(cx).project_name())
            .unwrap_or_default();
        let then: Continuation = Box::new(then);
        self.prompt_open = true;
        // Order matters on macOS: the last entry gets focus, so keep Save last.
        let answer = prompts::ask(
            window,
            cx,
            PromptLevel::Warning,
            &format!("Do you want to save the changes to \"{name}\"?"),
            Some("Your changes will be lost if you don't save them."),
            &["Don't Save", "Save"],
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            this.update_in(cx, |this, window, cx| {
                this.prompt_open = false;
                match choice {
                    Choice::Cancel => {}
                    Choice::Other(0) => then(this, window, cx),
                    Choice::Other(_) => {
                        if this.save_editor(cx) {
                            then(this, window, cx);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ---- selection ----------------------------------------------------------------

    /// Switch to another project, asking about unsaved edits first.
    pub(super) fn select(&mut self, id: ProjectId, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected == Some(id) && self.editor.is_some() {
            return;
        }
        self.confirm_unsaved(window, cx, move |this, window, cx| {
            this.load(id, window, cx)
        });
    }

    /// Open `id` in a fresh editor, discarding the current one.
    fn load(&mut self, id: ProjectId, window: &mut Window, cx: &mut Context<Self>) {
        match self.services.projects.load(id) {
            Ok(project) => {
                let services = self.services.clone();
                let editor = cx.new(|cx| ProjectEditor::new(services, project, window, cx));
                self._editor_subs = vec![
                    cx.subscribe(&editor, |this, _, ev: &EditorEvent, cx| match ev {
                        EditorEvent::Saved => {
                            this.refresh_list();
                            cx.notify();
                        }
                    }),
                    // Mirror unsaved state in the title bar (macOS "edited" dot).
                    cx.observe_in(&editor, window, |_, editor, window, cx| {
                        window.set_window_edited(editor.read(cx).is_dirty());
                    }),
                ];
                window.set_window_edited(false);
                self.editor = Some(editor);
                self.selected = Some(id);
                self.cursor = None;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!(
                    "Could not open the project: {e}. The file may be damaged or from a newer version of cuecut."
                ))
            }
        }
        cx.notify();
    }

    fn clear_selection(&mut self, window: &mut Window) {
        self.selected = None;
        self.editor = None;
        self._editor_subs.clear();
        self.cursor = None;
        window.set_window_edited(false);
    }

    pub(super) fn selected_index(&self) -> Option<usize> {
        let id = self.selected?;
        self.projects.iter().position(|p| p.id == id)
    }

    /// Row the keyboard cursor is on (defaults to the selected project).
    pub(super) fn cursor_index(&self) -> Option<usize> {
        self.cursor.or_else(|| self.selected_index())
    }

    fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.projects.len();
        if len == 0 {
            return;
        }
        let next = match self.cursor_index() {
            None if delta > 0 => 0,
            None => len - 1,
            Some(i) => i.saturating_add_signed(delta).min(len - 1),
        };
        self.cursor = Some(next);
        cx.notify();
    }

    pub(super) fn on_select_prev(
        &mut self,
        _: &SelectPrev,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_cursor(-1, cx);
    }

    pub(super) fn on_select_next(
        &mut self,
        _: &SelectNext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_cursor(1, cx);
    }

    pub(super) fn on_open_selected(
        &mut self,
        _: &OpenSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self
            .cursor_index()
            .and_then(|i| self.projects.get(i))
            .map(|p| p.id)
        {
            self.select(id, window, cx);
        }
    }

    // ---- commands (buttons, shortcuts and menu items) -------------------------------

    pub fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_unsaved(window, cx, |this, window, cx| {
            let name = unique_name(
                NEW_PROJECT_NAME,
                this.projects.iter().map(|p| p.name.as_str()),
            );
            let dir = this.services.default_output_dir.clone();
            match this.services.projects.create(&name, "", dir) {
                Ok(p) => {
                    this.refresh_list();
                    this.load(p.id(), window, cx);
                    this.focus_editor_name(window, cx);
                }
                Err(e) => {
                    this.error = Some(format!(
                        "Could not create a project: {e}. Check that the projects folder exists and is writable."
                    ))
                }
            }
            cx.notify();
        });
    }

    pub fn save(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.save_editor(cx);
    }

    pub fn process(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.process(window, cx));
        }
    }

    pub fn choose_inputs(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.choose_inputs(cx));
        }
    }

    pub fn cancel_process(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.cancel_process(cx));
        }
    }

    /// After New / Duplicate: put the cursor in the project name, ready to type.
    fn focus_editor_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.focus_name(window, cx));
        }
    }

    /// Duplicates the selected project as shown on screen: unsaved edits are saved
    /// first so the copy matches the editor. If saving fails nothing is duplicated.
    pub fn duplicate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        if self.is_dirty(cx) && !self.save_editor(cx) {
            self.error = Some(
                "Fix the highlighted fields so the project can be saved, then duplicate it.".into(),
            );
            cx.notify();
            return;
        }
        match self.services.projects.duplicate(id, None) {
            Ok(copy) => {
                self.refresh_list();
                self.load(copy.id(), window, cx);
                self.focus_editor_name(window, cx);
            }
            Err(e) => {
                self.error = Some(format!(
                "Could not duplicate the project: {e}. Check that the projects folder is writable."
            ))
            }
        }
        cx.notify();
    }

    pub fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        if self.prompt_open {
            return;
        }
        let name = self
            .projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        self.prompt_open = true;
        let answer = prompts::ask(
            window,
            cx,
            PromptLevel::Critical,
            &format!("Delete project \"{name}\"?"),
            Some("This removes the saved project file. Audio already written is not touched."),
            &["Delete"],
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            this.update_in(cx, |this, window, cx| {
                this.prompt_open = false;
                if choice != Choice::Other(0) {
                    return;
                }
                match this.services.projects.delete(id) {
                    Ok(()) => {
                        this.clear_selection(window);
                        this.refresh_list();
                        if let Some(first) = this.projects.first().map(|p| p.id) {
                            this.load(first, window, cx);
                        }
                    }
                    Err(e) => {
                        this.error = Some(format!(
                            "Could not delete the project: {e}. Check that the projects folder is writable."
                        ))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Every shortcut in one place; the only way to discover them on Windows, which
    /// has no menu bar.
    pub fn show_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prompt_open {
            return;
        }
        self.prompt_open = true;
        let detail = crate::actions::shortcut_list()
            .into_iter()
            .map(|(keys, what)| format!("{keys}    {what}"))
            .collect::<Vec<_>>()
            .join("\n");
        let answer = window.prompt(
            PromptLevel::Info,
            "Keyboard shortcuts",
            Some(&detail),
            &["OK"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            answer.await.ok();
            this.update(cx, |this, _| this.prompt_open = false).ok();
        })
        .detach();
    }

    pub fn about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prompt_open {
            return;
        }
        self.prompt_open = true;
        let detail = format!(
            "{TAGLINE}\n\nVersion {}\n\nSlices a WAV by MIDI marker pairs and loudness-normalises each slice.",
            env!("CARGO_PKG_VERSION")
        );
        let answer = window.prompt(PromptLevel::Info, APP_NAME, Some(&detail), &["OK"], cx);
        cx.spawn_in(window, async move |this, cx| {
            answer.await.ok();
            this.update(cx, |this, _| this.prompt_open = false).ok();
        })
        .detach();
    }

    /// Quit, after asking about unsaved edits.
    pub fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_unsaved(window, cx, |_, _, cx| cx.quit());
    }

    /// Window close button: allow immediately when clean, otherwise ask and close
    /// the window ourselves once the user has decided.
    fn should_close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.is_dirty(cx) {
            return true;
        }
        self.confirm_unsaved(window, cx, |_, window, _| window.remove_window());
        false
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = match &self.editor {
            Some(editor) => div().size_full().child(editor.clone()),
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    svg()
                        .path(assets::MARK)
                        .size(px(32.))
                        .text_color(cx.theme().muted_foreground.opacity(0.5)),
                )
                .child(widgets::muted(
                    format!("Select a project, or press {NEW_KEY} to create one."),
                    cx,
                )),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(self.error.clone().map(|e| {
                div()
                    .px_3()
                    .py_1()
                    .bg(cx.theme().danger.opacity(theme::DANGER_ROW_ALPHA))
                    .child(widgets::error_text(e, cx))
            }))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.render_sidebar(window, cx))
                    .child(div().flex_1().h_full().min_w_0().child(main)),
            )
    }
}
