//! The editor's panel layout.
//!
//! ```text
//! ┌──────────────────────────────────────────────────────┐
//! │ File  Edit  View  Play  Help           New scene     │  menu bar + status
//! ├────────────┬────────────────────────────┬────────────┤
//! │ Hierarchy  │                            │ Inspector  │
//! │            │        Viewport            │            │
//! ├────────────┴────────────────────────────┴────────────┤
//! │ Asset Browser                                        │
//! └──────────────────────────────────────────────────────┘
//! ```
//!
//! The viewport is rendered **before** egui (see [`crate::editor::viewport`]), using the
//! rectangle this function produced on the previous frame. The central panel therefore
//! carries no fill: the scene is already on the canvas underneath, and a filled frame
//! would paint over it.
//!
//! The layout returns [`LayoutMetrics`] instead of printing where it put things. The
//! viewport needs its rectangle to turn a pointer into a ray (phase 32), the gizmos need
//! it to place handles (phase 35), and the camera needs its height to pan at the right
//! scale.

use egui::{Align, Layout, Rect, RichText};

use crate::editor::dialog::DialogOutcome;
use crate::editor::editor_state::{Status, StatusKind};
use crate::editor::icons::IconSet;
use crate::editor::viewport::{self, ViewportInput};
use crate::editor::{EditorMode, EditorState, EditorTheme};
use crate::panels::{asset_browser, hierarchy, inspector};

/// Identifier of the menu bar panel, stable across frames.
pub const MENU_BAR_PANEL: &str = "giochi_editor_menu_bar";
/// Identifier of the left panel.
pub const HIERARCHY_PANEL: &str = "giochi_editor_hierarchy";
/// Identifier of the right panel.
pub const INSPECTOR_PANEL: &str = "giochi_editor_inspector";
/// Identifier of the bottom panel.
pub const ASSET_BROWSER_PANEL: &str = "giochi_editor_asset_browser";

/// What the layout produced this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutMetrics {
    /// The central rectangle the scene is rendered into, in points.
    ///
    /// `None` only if egui refused to allocate a central panel, which happens when the
    /// window is smaller than the side panels' minimum widths.
    pub viewport_rect: Option<Rect>,
    /// What the pointer did over the viewport this frame.
    pub input: ViewportInput,
    /// An asset released over the viewport, for the loop to instantiate.
    pub dropped_asset: Option<asset_browser::AssetDrag>,
}

/// Draws the whole editor chrome and returns the rectangles the rest of the editor needs.
pub fn draw(
    ctx: &egui::Context,
    state: &mut EditorState,
    theme: &EditorTheme,
    icons: Option<&IconSet>,
) -> LayoutMetrics {
    menu_bar(ctx, state, theme);

    if state.panels.hierarchy {
        egui::SidePanel::left(HIERARCHY_PANEL)
            .resizable(true)
            .default_width(260.0)
            .width_range(180.0..=440.0)
            .show(ctx, |ui| {
                panel_header(ui, "HIERARCHY", theme);
                if state.scene.is_some() {
                    hierarchy::draw(ui, state, icons, theme);
                } else {
                    hint(
                        ui,
                        "No scene open. File > New Scene (Ctrl+N).",
                        "Create, rename and parent nodes here once a scene is open.",
                        theme,
                    );
                }
            });
    }

    if state.panels.inspector {
        egui::SidePanel::right(INSPECTOR_PANEL)
            .resizable(true)
            .default_width(300.0)
            .width_range(220.0..=520.0)
            .show(ctx, |ui| {
                panel_header(ui, "INSPECTOR", theme);
                inspector::draw(ui, state, theme);
            });
    }

    if state.panels.asset_browser {
        egui::TopBottomPanel::bottom(ASSET_BROWSER_PANEL)
            .resizable(true)
            .default_height(170.0)
            .height_range(110.0..=420.0)
            .show(ctx, |ui| {
                panel_header(ui, "ASSET BROWSER", theme);
                asset_browser::draw(ui, state, theme);
            });
    }

    let mut metrics = LayoutMetrics::default();
    egui::CentralPanel::default()
        // No fill: the scene was drawn on the canvas before this pass. A filled frame
        // here would hide it (ADR-064).
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let _ = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            metrics.viewport_rect = Some(rect);
            metrics.input = viewport::read_input(ctx, Some(rect));

            // Phase 34: the viewport accepts an asset dragged out of the browser. egui
            // tracks the payload; the drop is reported through `metrics` so the loop can
            // mutate the scene (this closure already holds `&mut state` for the panels,
            // and doing it here would nest the borrows).
            metrics.dropped_asset = ui
                .interact(rect, egui::Id::new("giochi-viewport-drop"), egui::Sense::hover())
                .dnd_release_payload::<asset_browser::AssetDrag>()
                .map(|payload| (*payload).clone());

            // Phase 35a: the tool bar. It floats over the viewport instead of taking a
            // strip of its own, because a strip would move the rectangle the camera was
            // aimed with every time a tool changed.
            let mut requested: Option<EditorMode> = None;
            let mut toggle_snap = false;
            let mut toggle_space = false;
            egui::Area::new(egui::Id::new("giochi-toolbar"))
                .fixed_pos(rect.left_top() + egui::vec2(10.0, 8.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(theme.panel)
                        .stroke(egui::Stroke::new(1.0_f32, theme.surface_hover))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::same(4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (mode, label) in [
                                    (EditorMode::Select, "Q  Select"),
                                    (EditorMode::Translate, "W  Move"),
                                    (EditorMode::Rotate, "E  Rotate"),
                                    (EditorMode::Scale, "R  Scale"),
                                ] {
                                    let armed = state.mode == mode;
                                    if ui
                                        .selectable_label(armed, label)
                                        .on_hover_text(match mode {
                                            EditorMode::Select => "Click to select",
                                            EditorMode::Translate => "Drag an arrow to move",
                                            EditorMode::Rotate => "Drag a ring to rotate",
                                            EditorMode::Scale => "Drag a cube to stretch",
                                        })
                                        .clicked()
                                    {
                                        requested = Some(mode);
                                    }
                                }
                                ui.separator();
                                if ui
                                    .selectable_label(state.snap, "Snap")
                                    .on_hover_text(
                                        "Snap to 0.5 units, 15° and 0.1 scale. Hold Ctrl while \
                                         dragging to snap without the toggle.",
                                    )
                                    .clicked()
                                {
                                    toggle_snap = true;
                                }
                                let local =
                                    state.gizmo_space == crate::gizmos::GizmoSpace::Local;
                                if ui
                                    .selectable_label(local, if local { "Local" } else { "World" })
                                    .on_hover_text(
                                        "Gizmo axes: the scene's, or the selected node's own (X)",
                                    )
                                    .clicked()
                                {
                                    toggle_space = true;
                                }
                            });
                        });
                });
            if let Some(mode) = requested {
                state.set_mode(mode);
            }
            if toggle_snap {
                state.toggle_snap();
            }
            if toggle_space {
                state.toggle_gizmo_space();
            }

            match &state.scene {
                Some(scene) => {
                    let camera = &state.viewport_camera;
                    ui.painter().text(
                        rect.left_top() + egui::vec2(10.0, 40.0),
                        egui::Align2::LEFT_TOP,
                        format!(
                            "{} — {} object(s)",
                            scene.name,
                            scene.nodes.len()
                        ),
                        egui::FontId::proportional(12.0),
                        theme.muted,
                    );
                    ui.painter().text(
                        rect.left_bottom() + egui::vec2(10.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!(
                            "orbit RMB · pan MMB · zoom wheel · {} · {} space{} · dist {:.1}",
                            state.mode.name(),
                            state.gizmo_space.name(),
                            if state.snap { " · snap" } else { "" },
                            camera.distance
                        ),
                        egui::FontId::proportional(11.0),
                        theme.muted,
                    );
                }
                None => {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "VIEWPORT\nFile > New Scene  (Ctrl+N)",
                        egui::FontId::proportional(15.0),
                        theme.muted,
                    );
                }
            }
        });

    file_dialog(ctx, state);

    metrics
}

fn menu_bar(ctx: &egui::Context, state: &mut EditorState, theme: &EditorTheme) {
    egui::TopBottomPanel::top(MENU_BAR_PANEL).show(ctx, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui
                    .add(egui::Button::new("New Scene").shortcut_text("Ctrl+N"))
                    .clicked()
                {
                    if confirm_replace(state) {
                        state.new_scene();
                    }
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Open Scene…").shortcut_text("Ctrl+O"))
                    .clicked()
                {
                    if confirm_replace(state) {
                        state.open_dialog();
                    }
                    ui.close();
                }
                ui.separator();
                if ui.button("New Project…").clicked() {
                    state.new_project_dialog();
                    ui.close();
                }
                if ui.button("Open Project…").clicked() {
                    state.open_project_dialog();
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Import Asset…").shortcut_text("Ctrl+I"))
                    .clicked()
                {
                    state.import_dialog();
                    ui.close();
                }
                ui.separator();
                // Recent entries: scenes and projects in one submenu, because the user
                // thinks "the thing I was working on", not "a file of type scene". A
                // recent *scene* replaces the open scene, so it is behind the same
                // unsaved-changes guard as File > Open Scene.
                ui.menu_button("Open Recent", |ui| {
                    let recent = state.settings.recent.clone();
                    if recent.is_empty() {
                        ui.add_enabled(false, egui::Button::new("(nothing recent)"));
                    }
                    for entry in &recent {
                        let label = format!("{} ({})", entry.label(), kind_name(entry.kind));
                        if ui
                            .button(label)
                            .on_hover_text(entry.path.display().to_string())
                            .clicked()
                        {
                            match entry.kind {
                                crate::settings::RecentKind::Scene => {
                                    open_recent_scene(state, &entry.path);
                                }
                                crate::settings::RecentKind::Project => {
                                    if let Err(error) = state.open_project(&entry.path) {
                                        state.report(Status::error(error));
                                    }
                                }
                            }
                            ui.close();
                        }
                    }
                    if !recent.is_empty() {
                        ui.separator();
                        if ui.button("Clear Recent").clicked() {
                            state.clear_recent();
                            ui.close();
                        }
                    }
                });
                ui.separator();
                let autosave = state.find_autosave();
                if ui
                    .add_enabled(autosave.is_some(), egui::Button::new("Recover autosave"))
                    .on_hover_text(
                        autosave
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| "no autosave newer than the scene".to_owned()),
                    )
                    .clicked()
                {
                    state.recover_autosave();
                    ui.close();
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Save").shortcut_text("Ctrl+S"))
                    .clicked()
                {
                    state.save_or_ask();
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Save As…").shortcut_text("Ctrl+Shift+S"))
                    .clicked()
                {
                    state.save_dialog();
                    ui.close();
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    state.request_quit();
                    ui.close();
                }
            });

            ui.menu_button("Edit", |ui| {
                if ui.button("Preferences…").clicked() {
                    state.show_preferences = true;
                    ui.close();
                }
                ui.separator();
                let undo_label = state
                    .undo_label()
                    .map_or_else(|| "Undo".to_owned(), |label| format!("Undo {label}"));
                let redo_label = state
                    .redo_label()
                    .map_or_else(|| "Redo".to_owned(), |label| format!("Redo {label}"));
                if ui
                    .add_enabled(state.commands.can_undo(), egui::Button::new(undo_label))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    state.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(state.commands.can_redo(), egui::Button::new(redo_label))
                    .on_hover_text("Ctrl+Y")
                    .clicked()
                {
                    state.redo();
                    ui.close();
                }
                ui.separator();
                let has_selection = !state.selected.is_empty();
                let has_nodes = state
                    .scene
                    .as_ref()
                    .is_some_and(|scene| !scene.nodes.is_empty());
                if ui
                    .add_enabled(
                        has_selection,
                        egui::Button::new("Cut").shortcut_text("Ctrl+X"),
                    )
                    .clicked()
                {
                    state.cut_selected();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        has_selection,
                        egui::Button::new("Copy").shortcut_text("Ctrl+C"),
                    )
                    .clicked()
                {
                    state.copy_selected();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        !state.clipboard.is_empty(),
                        egui::Button::new("Paste").shortcut_text("Ctrl+V"),
                    )
                    .clicked()
                {
                    state.paste_clipboard();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        has_nodes,
                        egui::Button::new("Select All").shortcut_text("Ctrl+A"),
                    )
                    .clicked()
                {
                    state.select_all();
                    ui.close();
                }
                ui.separator();
                ui.menu_button("Create", |ui| {
                    for kind in crate::editor::node_edit::NEW_NODE_KINDS {
                        if ui.button(kind.label()).clicked() {
                            state.create_node(kind);
                            ui.close();
                        }
                    }
                    ui.separator();
                    for kind in crate::editor::node_edit::ShowcaseKind::ALL {
                        if ui
                            .button(kind.label())
                            .on_hover_text(kind.description())
                            .clicked()
                        {
                            state.create_showcase(kind);
                            ui.close();
                        }
                    }
                });
                if ui
                    .add_enabled(
                        has_selection,
                        egui::Button::new("Duplicate").shortcut_text("Ctrl+D"),
                    )
                    .clicked()
                {
                    state.duplicate_selected();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        has_selection,
                        egui::Button::new("Delete").shortcut_text("Del"),
                    )
                    .clicked()
                {
                    state.delete_selected();
                    ui.close();
                }
            });

            ui.menu_button("View", |ui| {
                ui.checkbox(&mut state.panels.hierarchy, "Hierarchy");
                ui.checkbox(&mut state.panels.inspector, "Inspector");
                ui.checkbox(&mut state.panels.asset_browser, "Asset Browser");
                ui.separator();
                if ui
                    .add(egui::Button::new("Frame Selection").shortcut_text("F"))
                    .on_hover_text(
                        "Zoom to the selection, or to the whole scene when nothing is selected",
                    )
                    .clicked()
                {
                    state.frame_selected();
                    ui.close();
                }
                if ui.button("Frame Scene").clicked() {
                    if let Some(scene) = &state.scene {
                        if let Some((min, max)) = scene.mesh_bounds() {
                            state.viewport_camera.frame_aabb(min, max);
                        } else {
                            state.viewport_camera = Default::default();
                        }
                    }
                    ui.close();
                }
                ui.separator();
                if ui
                    .checkbox(&mut state.snap, "Snap to grid")
                    .on_hover_text(
                        "Translation 0.5, rotation 15°, scale 0.1 — Ctrl snaps while dragging",
                    )
                    .changed()
                {
                    state.status = Status::info(if state.snap { "Snap on" } else { "Snap off" });
                }
                let mut local = state.gizmo_space == crate::gizmos::GizmoSpace::Local;
                if ui
                    .checkbox(&mut local, "Local gizmo axes")
                    .on_hover_text("Translate and rotate along the node's own axes (X)")
                    .changed()
                {
                    state.set_gizmo_space(if local {
                        crate::gizmos::GizmoSpace::Local
                    } else {
                        crate::gizmos::GizmoSpace::World
                    });
                }
            });

            ui.menu_button("Play", |ui| {
                if ui
                    .add(egui::Button::new("Play").shortcut_text("F5"))
                    .on_hover_text(
                        "Render the scene with the engine's 3D renderer in its own window. \
                         The editor stays as it is; Esc or the window's ✕ stops it.",
                    )
                    .clicked()
                {
                    state.request_play();
                    ui.close();
                }
                ui.separator();
                planned(ui, "Pause", "F7", 45);
                planned(ui, "Stop", "F6", 45);
            });

            ui.menu_button("Help", |ui| {
                if ui.button("Keyboard Shortcuts").clicked() {
                    state.show_shortcuts = true;
                    ui.close();
                }
                if ui.button("About giochi-editor").clicked() {
                    state.show_about = true;
                    ui.close();
                }
            });

            // The status line is part of the menu bar rather than a second panel: the
            // bottom edge already belongs to the asset browser, and a one-line bar would
            // take height from the viewport for a message that is usually empty.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !state.status.text.is_empty() {
                    let color = match state.status.kind {
                        StatusKind::Error => theme.danger,
                        StatusKind::Warning => egui::Color32::from_rgb(0xd8, 0xa8, 0x40),
                        StatusKind::Idle | StatusKind::Info => theme.muted,
                    };
                    ui.label(RichText::new(&state.status.text).small().color(color));
                }
            });
        });
    });
}

/// Refuses to replace a scene with unsaved changes, and says why.
fn confirm_replace(state: &mut EditorState) -> bool {
    if state.dirty {
        state.report(Status::warning(
            "unsaved changes — Save (Ctrl+S) before replacing the scene",
        ));
        false
    } else {
        true
    }
}

/// Opens a recent scene entry, refusing to discard unsaved work.
///
/// The same guard as `File > Open Scene`: a recent entry is one click away instead of a
/// dialog, which is more reason to check, not less.
fn open_recent_scene(state: &mut EditorState, path: &std::path::Path) -> bool {
    if !confirm_replace(state) {
        return false;
    }
    match state.open_scene(path) {
        Ok(()) => true,
        Err(error) => {
            state.report(Status::error(error));
            false
        }
    }
}

fn file_dialog(ctx: &egui::Context, state: &mut EditorState) {
    let Some(mut dialog) = state.dialog.take() else {
        return;
    };
    match dialog.show(ctx) {
        DialogOutcome::Pending => state.dialog = Some(dialog),
        DialogOutcome::Open(path) => {
            // The same outcome serves three dialogs; which one it is decides what an
            // "open" means. A project directory is a directory, a scene is a `.scene`
            // file, and an import is any file.
            let is_project = dialog.kind == crate::editor::DialogKind::OpenProject;
            let is_import = dialog.kind == crate::editor::DialogKind::ImportAsset;
            let result = if is_project {
                state.open_project(&path)
            } else if is_import {
                state.import_asset(&path).map(|_| ())
            } else if !confirm_replace(state) {
                // The dialog is not modal; the scene can gain edits while it is open.
                Ok(())
            } else {
                state.open_scene(&path)
            };
            if let Err(error) = result {
                state.report(Status::error(error));
            }
        }
        DialogOutcome::Save(path) => {
            if let Err(error) = state.save_scene_as(&path) {
                state.report(Status::error(error));
            }
        }
        DialogOutcome::CreateProject { parent, name } => {
            if let Err(error) = state.create_project(&parent, &name) {
                state.report(Status::error(error));
            }
        }
        DialogOutcome::Cancel => {}
    }
}

/// A menu entry that exists in the plan but not in this phase.
///
/// Disabled rather than hidden: an editor whose menus change shape between phases is
/// harder to review than one that says which phase each action lands in.
/// The word the recent menu uses for a kind.
fn kind_name(kind: crate::settings::RecentKind) -> &'static str {
    match kind {
        crate::settings::RecentKind::Scene => "scene",
        crate::settings::RecentKind::Project => "project",
    }
}

/// The rename prompt: one text field, Enter or a button commits, Esc cancels.
///
/// A modal for the same reason the quit prompt is one: while a name is being typed,
/// Delete, W and Ctrl+Z must be text, not scene edits.
pub fn draw_rename_prompt(ctx: &egui::Context, state: &mut EditorState, theme: &EditorTheme) {
    let Some(mut rename) = state.rename.take() else {
        return;
    };
    let mut commit = false;
    let mut cancel = false;
    egui::Modal::new(egui::Id::new("giochi-rename-prompt")).show(ctx, |ui| {
        ui.set_min_width(320.0);
        let title = state
            .scene
            .as_ref()
            .and_then(|scene| scene.node(rename.id))
            .map_or_else(
                || "Rename node".to_owned(),
                |node| format!("Rename “{}”", node.name),
            );
        ui.heading(title);
        let response = ui.add(
            egui::TextEdit::singleline(&mut rename.text)
                .desired_width(f32::INFINITY)
                .hint_text("node name"),
        );
        response.request_focus();
        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            commit = true;
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Rename").clicked() {
                commit = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Enter confirms · Esc cancels")
                .small()
                .color(theme.muted),
        );
    });
    if commit {
        state.rename = Some(rename);
        state.commit_rename();
    } else if !cancel {
        state.rename = Some(rename);
    }
}

/// The "save before quitting?" prompt.
///
/// A modal window, not a status message: quitting is the one action that can destroy work,
/// and it has to be answered before anything else happens. "Discard" is armed on the first
/// press, so a misplaced click on the wrong button does not throw the scene away.
pub fn draw_quit_prompt(ctx: &egui::Context, state: &mut EditorState, theme: &EditorTheme) {
    let Some(mut prompt) = state.quit_prompt else {
        return;
    };
    let name = state.scene_name().unwrap_or_else(|| "scene".to_owned());
    egui::Modal::new(egui::Id::new("giochi-quit-prompt")).show(ctx, |ui| {
        ui.set_min_width(320.0);
        ui.heading("Save before quitting?");
        ui.label(format!("“{name}” has unsaved changes."));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Save and quit").clicked() {
                state.answer_quit(crate::editor::editor_state::QuitChoice::Save);
                return;
            }
            let discard = if prompt.discard_armed {
                "Click again to discard"
            } else {
                "Discard"
            };
            if ui.button(discard).clicked() {
                if prompt.discard_armed {
                    state.answer_quit(crate::editor::editor_state::QuitChoice::Discard);
                    return;
                }
                prompt.discard_armed = true;
                state.quit_prompt = Some(prompt);
            }
            if ui
                .button(egui::RichText::new("Cancel").color(theme.accent))
                .clicked()
            {
                state.answer_quit(crate::editor::editor_state::QuitChoice::Cancel);
            }
        });
    });
}

/// Every shortcut the editor has, in one list so the window and the guide cannot drift.
pub const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+N", "new scene"),
    ("Ctrl+O", "open scene"),
    ("Ctrl+S", "save"),
    ("Ctrl+Shift+S", "save as"),
    ("Ctrl+I", "import an asset"),
    ("Ctrl+Z", "undo"),
    ("Ctrl+Y / Ctrl+Shift+Z", "redo"),
    (
        "Ctrl+C / Ctrl+X / Ctrl+V",
        "copy / cut / paste the selection",
    ),
    ("Ctrl+A", "select every node"),
    ("Ctrl+D", "duplicate the selection"),
    ("Del / Backspace", "delete the selection"),
    ("Q / W / E / R", "select / move / rotate / scale"),
    ("X", "toggle world / local gizmo axes"),
    ("F", "frame the selection"),
    (
        "Ctrl (while dragging)",
        "snap to 0.5 units, 15° or 0.1 scale",
    ),
    ("F2", "in-game console"),
    ("F5", "play preview"),
    ("Esc", "quit (when no text field or dialog owns the key)"),
];

/// The Help and Preferences windows.
///
/// Plain `egui::Window`s rather than modals: none of them blocks the editor, and a keyboard
/// reference you have to dismiss before you can type is a joke.
pub fn draw_help_windows(ctx: &egui::Context, state: &mut EditorState, theme: &EditorTheme) {
    if state.show_shortcuts {
        let mut open = true;
        egui::Window::new("Keyboard Shortcuts")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("giochi-shortcuts")
                    .num_columns(2)
                    .spacing([18.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (keys, action) in SHORTCUTS {
                            ui.label(egui::RichText::new(*keys).monospace().strong());
                            ui.label(*action);
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "Viewport: right drag orbits, middle drag pans, wheel zooms.",
                    )
                    .small()
                    .color(theme.muted),
                );
            });
        state.show_shortcuts = open;
    }

    if state.show_about {
        let mut open = true;
        egui::Window::new("About giochi-editor")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("giochi-editor");
                ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
                ui.label(format!("engine {}", giochi_engine::VERSION));
                ui.separator();
                ui.label("Salto B — visual editor for GIOCHI-ENGINE");
                ui.label(
                    egui::RichText::new("https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D")
                        .small()
                        .color(theme.muted),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("settings: {}", state.settings_path.display()))
                        .small()
                        .color(theme.muted),
                );
            });
        state.show_about = open;
    }

    if state.show_preferences {
        let mut open = true;
        let mut close = false;
        egui::Window::new("Preferences")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Autosave");
                let mut seconds = state.settings.autosave_seconds;
                let response = ui.add(
                    egui::DragValue::new(&mut seconds)
                        .speed(1.0)
                        .range(0..=3600)
                        .suffix(" s"),
                );
                if response.changed() {
                    state.settings.autosave_seconds = seconds;
                    // The timer takes the new interval immediately rather than at the next
                    // session: a setting that only applies after a restart is a bug report.
                    state.autosave.reset(state.settings.autosave_interval());
                }
                ui.label(
                    egui::RichText::new("0 disables autosave")
                        .small()
                        .color(theme.muted),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save settings").clicked() {
                        match state.save_settings() {
                            Ok(()) => {
                                state.report(Status::info("Settings saved"));
                                close = true;
                            }
                            Err(error) => {
                                state.report(Status::error(format!("Could not save: {error}")));
                            }
                        }
                    }
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });
        state.show_preferences = open && !close;
    }
}

fn planned(ui: &mut egui::Ui, label: &str, shortcut: &str, phase: u8) {
    let button = egui::Button::new(label).shortcut_text(shortcut);
    ui.add_enabled(false, button)
        .on_disabled_hover_text(format!("Phase {phase}"));
}

fn panel_header(ui: &mut egui::Ui, title: &str, theme: &EditorTheme) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .strong()
                .size(12.0)
                .color(theme.foreground),
        );
    });
    ui.separator();
}

fn hint(ui: &mut egui::Ui, what: &str, phase: &str, theme: &EditorTheme) {
    ui.add_space(6.0);
    ui.label(RichText::new(what).color(theme.muted).small());
    ui.add_space(2.0);
    ui.label(RichText::new(phase).color(theme.muted).small().italics());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::EditorMode;

    /// Runs the layout for a couple of passes at `size`.
    fn layout_at(size: [f32; 2], state: &mut EditorState) -> LayoutMetrics {
        let ctx = egui::Context::default();
        let theme = EditorTheme::dark();
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0], size[1]),
            )),
            ..Default::default()
        };
        // Two passes: egui settles the panels' default sizes on the first.
        let _ = ctx.run(input(), |ctx| {
            theme.apply(ctx);
            draw(ctx, state, &theme, None);
        });
        let mut metrics = LayoutMetrics::default();
        let _ = ctx.run(input(), |ctx| {
            theme.apply(ctx);
            metrics = draw(ctx, state, &theme, None);
        });
        metrics
    }

    #[test]
    fn the_viewport_gets_the_space_the_panels_leave() {
        let mut state = EditorState::new();
        let metrics = layout_at([1600.0, 900.0], &mut state);
        let rect = metrics
            .viewport_rect
            .expect("a 1600x900 window has a viewport");

        assert!(
            rect.width() > 500.0,
            "viewport is {} wide, expected the central strip",
            rect.width()
        );
        assert!(
            rect.height() > 300.0,
            "viewport is {} tall, expected to sit above the asset browser",
            rect.height()
        );
    }

    #[test]
    fn hiding_a_panel_gives_its_space_to_the_viewport() {
        let mut with_all = EditorState::new();
        let all = layout_at([1600.0, 900.0], &mut with_all)
            .viewport_rect
            .expect("viewport");

        let mut without_side = EditorState::new();
        without_side.panels.hierarchy = false;
        without_side.panels.inspector = false;
        let wide = layout_at([1600.0, 900.0], &mut without_side)
            .viewport_rect
            .expect("viewport");

        assert!(
            wide.width() > all.width(),
            "{} should be wider than {}",
            wide.width(),
            all.width()
        );
    }

    #[test]
    fn the_layout_draws_without_a_scene_and_changes_nothing() {
        let mut state = EditorState::new();
        let metrics = layout_at([1280.0, 720.0], &mut state);
        assert!(metrics.viewport_rect.is_some());
        assert!(!state.dirty);
        assert!(!state.quit_requested());
        assert_eq!(state.mode, EditorMode::Select);
        assert_eq!(state.dialog, None);
    }

    #[test]
    fn the_layout_draws_a_scene_without_panicking() {
        let mut state = EditorState::new();
        state.new_scene();
        let metrics = layout_at([1600.0, 900.0], &mut state);
        assert!(metrics.viewport_rect.is_some());
        assert!(state.scene.is_some());
    }

    #[test]
    fn a_dirty_scene_is_not_replaced_silently() {
        let mut state = EditorState::new();
        state.new_scene();
        state.mark_dirty();
        assert!(!confirm_replace(&mut state));
        assert_eq!(state.status.kind, StatusKind::Warning);

        state.mark_saved();
        assert!(confirm_replace(&mut state));
    }

    #[test]
    fn a_recent_scene_respects_the_unsaved_changes_guard() {
        // A recent entry is one click away instead of a dialog, which is more reason to
        // check for unsaved work, not less.
        let path = std::env::temp_dir().join(format!("giochi-recent-{}.scene", std::process::id()));
        let mut writer = EditorState::new();
        writer.new_scene();
        writer.save_scene_as(&path).expect("saved");

        let mut dirty = EditorState::new();
        dirty.new_scene();
        dirty.mark_dirty();
        assert!(!open_recent_scene(&mut dirty, &path));
        assert!(dirty.dirty, "nothing was discarded");
        assert_eq!(dirty.scene_path, None, "the dirty scene stayed open");
        assert_eq!(dirty.scene.as_ref().map(|scene| scene.nodes.len()), Some(3));
        assert_eq!(dirty.status.kind, StatusKind::Warning);

        let mut clean = EditorState::new();
        clean.new_scene();
        assert!(open_recent_scene(&mut clean, &path), "a clean scene opens");
        assert_eq!(clean.scene_path.as_deref(), Some(path.as_path()));
        assert!(!clean.dirty);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_tiny_window_still_produces_a_layout() {
        let mut state = EditorState::new();
        // Smaller than the side panels' minima: egui clamps them, and the central panel
        // may collapse to nothing. The point is that drawing does not panic.
        let _ = layout_at([320.0, 240.0], &mut state);
    }
}
