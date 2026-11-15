//! App-wide actions, their key bindings and the native menu bar.
//!
//! Buttons, shortcuts and menu items all dispatch the same actions; the handlers
//! are registered globally and forward to the main window's [`AppView`], so they
//! work wherever keyboard focus happens to be.
use crate::views::AppView;
use gpui::{
    actions, Action, App, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType, WeakEntity, Window,
    WindowHandle,
};
use gpui_component::{input, Root};

actions!(
    cuecut,
    [
        Quit,
        About,
        NewProject,
        SaveProject,
        DuplicateProject,
        DeleteProject,
        ProcessProject,
        ChooseInputs,
        CancelProcess,
        ShowShortcuts,
        Minimize,
        Zoom,
    ]
);

pub const APP_NAME: &str = "cuecut";
pub const TAGLINE: &str = "Audio, ready for play.";

/// Every app shortcut, for the Keyboard Shortcuts sheet (Help menu, sidebar, ⌘/).
/// Keys use the platform's own notation.
pub fn shortcut_list() -> Vec<(&'static str, &'static str)> {
    let mac = cfg!(target_os = "macos");
    let k = |m: &'static str, o: &'static str| if mac { m } else { o };
    vec![
        (k("⌘N", "Ctrl+N"), "New project"),
        (k("⌘D", "Ctrl+D"), "Duplicate project"),
        (k("⌘⌫", "Ctrl+Delete"), "Delete project"),
        (k("⌘S", "Ctrl+S"), "Save project"),
        (
            k("⌘O", "Ctrl+O"),
            "Choose MIDI and WAV (or drop them on the window)",
        ),
        (k("⌘⇧N", "Ctrl+Shift+N"), "Add asset"),
        (
            k("⌥↑ / ⌥↓", "Alt+↑ / Alt+↓"),
            "Move the focused asset up / down",
        ),
        ("↑ / ↓, Space", "Move through markers, check or uncheck"),
        (k("⌘↩", "Ctrl+Enter"), "Process"),
        (k("⌘. or Esc", "Ctrl+. or Esc"), "Cancel processing"),
        ("Esc", "Close the results screen"),
        ("↑ / ↓, Enter", "Move through projects, open"),
        (k("⌘/", "Ctrl+/"), "Show this list"),
    ]
}

/// `cmd` on macOS, `ctrl` elsewhere (GPUI's `secondary` modifier).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("secondary-n", NewProject, None),
        KeyBinding::new("secondary-s", SaveProject, None),
        KeyBinding::new("secondary-d", DuplicateProject, None),
        KeyBinding::new("secondary-enter", ProcessProject, None),
        KeyBinding::new("secondary-o", ChooseInputs, None),
        KeyBinding::new("secondary-.", CancelProcess, None),
        KeyBinding::new("secondary-/", ShowShortcuts, None),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-backspace", DeleteProject, None),
        KeyBinding::new("cmd-m", Minimize, None),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("ctrl-delete", DeleteProject, None),
    ]);
}

/// Native menu bar (macOS). The Edit items dispatch gpui-component's input
/// actions, so they act on whichever text field has focus.
pub fn set_menus(cx: &mut App) {
    cx.set_menus(vec![
        Menu {
            name: APP_NAME.into(),
            items: vec![
                MenuItem::action(format!("About {APP_NAME}"), About),
                MenuItem::separator(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {APP_NAME}"), Quit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New Project", NewProject),
                MenuItem::action("Duplicate", DuplicateProject),
                MenuItem::separator(),
                MenuItem::action("Save", SaveProject),
                MenuItem::separator(),
                MenuItem::action("Choose MIDI and WAV…", ChooseInputs),
                MenuItem::action("Process", ProcessProject),
                MenuItem::action("Cancel Processing", CancelProcess),
                MenuItem::separator(),
                MenuItem::action("Delete…", DeleteProject),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
                MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
                MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
                MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
                MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            ],
        },
        Menu {
            name: "Window".into(),
            items: vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", Zoom),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![MenuItem::action("Keyboard Shortcuts", ShowShortcuts)],
        },
    ]);
}

/// Route app actions to the main window's [`AppView`]. Handlers run while the
/// window is already being updated (action dispatch), so the work is deferred.
pub fn register(cx: &mut App, window: WindowHandle<Root>, view: WeakEntity<AppView>) {
    fn route<A: Action>(
        cx: &mut App,
        window: WindowHandle<Root>,
        view: WeakEntity<AppView>,
        f: fn(&mut AppView, &mut Window, &mut gpui::Context<AppView>),
    ) {
        cx.on_action(move |_: &A, cx| {
            let view = view.clone();
            cx.defer(move |cx| {
                window
                    .update(cx, |_, window, cx| {
                        view.update(cx, |v, cx| f(v, window, cx)).ok();
                    })
                    .ok();
            });
        });
    }
    route::<NewProject>(cx, window, view.clone(), AppView::new_project);
    route::<SaveProject>(cx, window, view.clone(), AppView::save);
    route::<DuplicateProject>(cx, window, view.clone(), AppView::duplicate_selected);
    route::<DeleteProject>(cx, window, view.clone(), AppView::delete_selected);
    route::<ProcessProject>(cx, window, view.clone(), AppView::process);
    route::<ChooseInputs>(cx, window, view.clone(), AppView::choose_inputs);
    route::<CancelProcess>(cx, window, view.clone(), AppView::cancel_process);
    route::<ShowShortcuts>(cx, window, view.clone(), AppView::show_shortcuts);
    route::<About>(cx, window, view.clone(), AppView::about);
    route::<Minimize>(cx, window, view.clone(), |_, w, _| w.minimize_window());
    route::<Zoom>(cx, window, view.clone(), |_, w, _| w.zoom_window());

    // Quit asks about unsaved changes first; with the window gone, just quit.
    cx.on_action(move |_: &Quit, cx| {
        let view = view.clone();
        cx.defer(move |cx| {
            let asked = window
                .update(cx, |_, window, cx| {
                    view.update(cx, |v, cx| v.request_quit(window, cx)).is_ok()
                })
                .unwrap_or(false);
            if !asked {
                cx.quit();
            }
        });
    });
}
