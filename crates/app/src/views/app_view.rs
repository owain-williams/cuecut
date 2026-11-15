//! Top-level window content: project list sidebar + editor for the selected project.
use crate::services::Services;
use application::ProjectSummary;
use domain::ProjectId;
use gpui::{div, prelude::*, Context, Entity, PromptLevel, Subscription, Window};
use gpui_component::{h_flex, v_flex, ActiveTheme};

use super::{
    project_editor::{EditorEvent, ProjectEditor},
    widgets,
};

pub struct AppView {
    pub(super) services: Services,
    pub(super) projects: Vec<ProjectSummary>,
    pub(super) selected: Option<ProjectId>,
    pub(super) error: Option<String>,
    editor: Option<Entity<ProjectEditor>>,
    _editor_sub: Option<Subscription>,
}

impl AppView {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            services,
            projects: Vec::new(),
            selected: None,
            error: None,
            editor: None,
            _editor_sub: None,
        };
        this.refresh_list();
        if let Some(first) = this.projects.first().map(|p| p.id) {
            this.select(first, window, cx);
        }
        this
    }

    fn refresh_list(&mut self) {
        match self.services.projects.list() {
            Ok(list) => self.projects = list,
            Err(e) => self.error = Some(format!("Could not list projects: {e}")),
        }
    }

    pub(super) fn select(&mut self, id: ProjectId, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected == Some(id) && self.editor.is_some() {
            return;
        }
        match self.services.projects.load(id) {
            Ok(project) => {
                let services = self.services.clone();
                let editor = cx.new(|cx| ProjectEditor::new(services, project, window, cx));
                self._editor_sub =
                    Some(
                        cx.subscribe(&editor, |this, _, ev: &EditorEvent, cx| match ev {
                            EditorEvent::Saved => {
                                this.refresh_list();
                                cx.notify();
                            }
                        }),
                    );
                self.editor = Some(editor);
                self.selected = Some(id);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Could not open project: {e}")),
        }
        cx.notify();
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.editor = None;
        self._editor_sub = None;
    }

    pub(super) fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.services.default_output_dir.clone();
        match self.services.projects.create("New project", "", dir) {
            Ok(p) => {
                self.refresh_list();
                self.select(p.id(), window, cx);
            }
            Err(e) => self.error = Some(format!("Could not create project: {e}")),
        }
        cx.notify();
    }

    /// Duplicates the *saved* version of the selected project.
    pub(super) fn duplicate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        match self.services.projects.duplicate(id, None) {
            Ok(copy) => {
                self.refresh_list();
                self.select(copy.id(), window, cx);
            }
            Err(e) => self.error = Some(format!("Could not duplicate project: {e}")),
        }
        cx.notify();
    }

    pub(super) fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        let name = self
            .projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Delete project \"{name}\"?"),
            Some("This removes the saved project file. Audio already written is not touched."),
            &["Delete", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                match this.services.projects.delete(id) {
                    Ok(()) => {
                        this.clear_selection();
                        this.refresh_list();
                        if let Some(first) = this.projects.first().map(|p| p.id) {
                            this.select(first, window, cx);
                        }
                    }
                    Err(e) => this.error = Some(format!("Could not delete project: {e}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = match &self.editor {
            Some(editor) => div().size_full().child(editor.clone()),
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(widgets::muted(
                    "Create or select a project to get started.",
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
                    .bg(cx.theme().danger.opacity(0.15))
                    .child(widgets::error_text(e, cx))
            }))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.render_sidebar(cx))
                    .child(div().flex_1().h_full().min_w_0().child(main)),
            )
    }
}
