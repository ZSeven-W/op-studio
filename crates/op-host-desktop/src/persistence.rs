//! Desktop `.pen` / `.op` Save and Open dialog flow.
//!
//! Owns native pickers, [`run_action`] routing, and error dialogs.

use std::path::PathBuf;

use op_editor_core::EditorState;
use op_host_native::WidgetHostNative;
#[cfg(test)]
use op_host_services::doc_io::active_page_bbox;
use op_host_services::doc_io::{
    load_editor_state_with_report, preserve_app_preferences, save_to_path, set_file_name_display,
    ActionOutcome, DocIoError, ErrorKind,
};

use crate::persistence_error::DocumentOpenError;

/// Document extensions for the native file-dialog filter (`.op` is the
/// canonical format, `.pen` the legacy alias). Order is cosmetic — save
/// dialogs always seed an explicit `.op` file name.
pub(crate) const DOCUMENT_EXTENSIONS: &[&str] = &["op", "pen"];

/// Production Save As is async via [`crate::file_dialog::FileDialogHost`].
/// Tests inject a path through [`handle_save_as_with`]; this residual never
/// opens a native picker.
fn save_as_dialog(_state: &EditorState) -> Result<Option<PathBuf>, DocIoError> {
    Ok(None)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a Save As outcome may require scheduling a collaboration fork"]
pub(crate) enum SaveActionOutcome {
    Saved,
    Cancelled,
    Failed,
    Rejected,
    BackgroundForkRequired,
}

impl SaveActionOutcome {
    fn into_action_outcome(self) -> ActionOutcome {
        match self {
            Self::Saved => ActionOutcome::Saved,
            Self::BackgroundForkRequired => ActionOutcome::SaveAsForkRequired,
            Self::Cancelled | Self::Failed | Self::Rejected => ActionOutcome::Noop,
        }
    }
}

/// Cmd+S — save to `current_path` if known, else fall through to Save As.
/// Collaboration-bound Save As returns an explicit background-fork request;
/// this synchronous residual never detaches a session identity.
pub fn handle_save(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
) -> SaveActionOutcome {
    let action = if current_path.is_some() {
        op_editor_core::CollabGateAction::SaveShared
    } else {
        op_editor_core::CollabGateAction::SaveFork
    };
    if !host.gate_collaboration_action(action, op_editor_core::CollabEditSource::User) {
        return SaveActionOutcome::Rejected;
    }
    if let Some(path) = current_path.clone() {
        match save_to_path(host.editor_state(), &path) {
            Err(e) => {
                eprintln!("[save] {e}");
                show_error_dialog(host, ErrorKind::Save, Some(&path), &e.to_string());
                return SaveActionOutcome::Failed;
            }
            Ok(()) => {
                crate::settings_io::touch_recent(host, &path);
                set_display_name(host, Some(&path));
                host.editor_state_mut().mark_saved_revision();
                return SaveActionOutcome::Saved;
            }
        }
    }
    handle_save_as(host, current_path, window)
}

fn set_display_name(host: &mut WidgetHostNative, path: Option<&std::path::Path>) {
    set_file_name_display(host.editor_state_mut(), path);
}

fn viewport_size_for_window(window: Option<&winit::window::Window>) -> (f32, f32) {
    window
        .map(|w| {
            let size = w.inner_size();
            let scale = w.scale_factor() as f32;
            (size.width as f32 / scale, size.height as f32 / scale)
        })
        .unwrap_or((super::INITIAL_VIEWPORT_W, super::INITIAL_VIEWPORT_H))
}

pub(crate) fn fit_loaded_document(
    host: &mut WidgetHostNative,
    window: Option<&winit::window::Window>,
) {
    let (vw, vh) = viewport_size_for_window(window);
    if host.workspace_visible() {
        host.apply_workspace_fit(vw, vh);
    } else {
        host.fit_content_to_viewport(vw, vh);
    }
    // A shared document (one carrying a share recipe) opens in the Studio
    // workspace with its Make-one-like-this banner; any other stays put.
    host.adopt_shared_recipe_view(vw, vh);
    host.mark_editor_state_dirty();
}

pub(crate) fn requires_background_save_as_fork(state: &EditorState) -> bool {
    let collab = &state.editor_ui.collab;
    if collab.authenticated_session().is_some()
        || collab.pending_edit != op_editor_core::CollabPendingEditUi::None
    {
        return true;
    }
    // Authentication metadata is intentionally absent during these
    // transitions. Fail closed until the runtime returns to a genuinely
    // unbound phase.
    !matches!(
        collab.phase,
        op_editor_core::CollabConnectionPhase::Idle
            | op_editor_core::CollabConnectionPhase::Discovering
    )
}

/// Synchronous Save As residual for tests that inject a path through
/// [`handle_save_as_with`]. Production menu/shortcut Save As uses
/// `request_background_save_as`. A collaboration identity is routed back to
/// the desktop's background fork dispatcher before any write can run.
pub fn handle_save_as(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
) -> SaveActionOutcome {
    handle_save_as_with(host, current_path, window, save_as_dialog, |host, error| {
        eprintln!("[save as] {error}");
        show_error_dialog(host, ErrorKind::Save, None, &error.to_string());
    })
}

fn handle_save_as_with(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
    save: impl FnOnce(&EditorState) -> Result<Option<PathBuf>, DocIoError>,
    report_error: impl FnOnce(&WidgetHostNative, &DocIoError),
) -> SaveActionOutcome {
    if requires_background_save_as_fork(host.editor_state()) {
        return SaveActionOutcome::BackgroundForkRequired;
    }
    match save(host.editor_state()) {
        Ok(Some(path)) => {
            crate::settings_io::touch_recent(host, &path);
            // Mirror handle_save: refresh the in-chrome file name too, not
            // just the OS window title — without this, first Save As writes
            // the file but the TopBar keeps showing "Untitled".
            set_display_name(host, Some(&path));
            host.editor_state_mut().mark_saved_revision();
            *current_path = Some(path);
            refresh_title(current_path, window);
            SaveActionOutcome::Saved
        }
        Ok(None) => SaveActionOutcome::Cancelled,
        Err(e) => {
            report_error(host, &e);
            SaveActionOutcome::Failed
        }
    }
}

fn load_into_host(
    host: &mut WidgetHostNative,
    path: &std::path::Path,
) -> Result<Option<PathBuf>, DocumentOpenError> {
    if !host.gate_collaboration_action(
        op_editor_core::CollabGateAction::ReplaceDocument,
        op_editor_core::CollabEditSource::User,
    ) {
        return Ok(None);
    }
    // Home, its recent list, and an ordinary workspace all open into the
    // same simple view. A hidden workspace can belong to a professional
    // editor, so its existence (or the startup preference) is not the mode.
    let open_in_normal_mode = host.home_visible() || host.workspace_visible();
    let loaded_source_state = crate::figma_import_session::capture_output_state(path)?;
    let locale = host.editor_state().editor_ui.locale;
    let loaded = load_editor_state_with_report(path, locale);
    crate::heap_pressure::schedule_relief("document load parse");
    let loaded = loaded?;
    let mut state = loaded.state;
    preserve_app_preferences(host.editor_state(), &mut state);
    state.editor_ui.home.hide();
    if crate::legacy_op_upgrade::upgrade_prompt_needed(path, &loaded.report) {
        #[cfg(not(test))]
        {
            let report = loaded.report.clone();
            let locale_state_locale = state.editor_ui.locale;
            let mut slot = Some(state);
            let parked = crate::message_dialog::with_bound_host(|dialogs, _window| {
                dialogs.pending_legacy_open = Some(crate::file_dialog::PendingLegacyOpen {
                    state: slot.take().expect("loaded state"),
                    source_path: path.to_path_buf(),
                    report,
                    loaded_source_state,
                    open_in_normal_mode,
                    outgoing_identity: crate::file_dialog::DocumentIdentity {
                        epoch: host.document_epoch(),
                        generation: host.editor_state().document_generation(),
                    },
                    outgoing_revision: host.editor_state().document_revision(),
                });
            });
            if parked.is_some() {
                // Start the prompt only after the host borrow ends.
                // `start_upgrade_prompt` re-enters `with_bound_host`.
                let started = crate::legacy_op_upgrade::start_upgrade_prompt_with_locale(
                    locale_state_locale,
                    path,
                );
                if started {
                    return Ok(None);
                }
                if let Some(pending) = crate::message_dialog::with_bound_host(|dialogs, _| {
                    dialogs.pending_legacy_open.take()
                })
                .flatten()
                {
                    state = pending.state;
                } else {
                    return Ok(None);
                }
            } else {
                state = slot.take().expect("loaded state");
            }
        }
        #[cfg(test)]
        {
            let _ = crate::legacy_op_upgrade::prompt_and_save(
                &mut state,
                path,
                &loaded.report,
                loaded_source_state,
            )?;
        }
    } else {
        let bound_path = crate::legacy_op_upgrade::prompt_and_save(
            &mut state,
            path,
            &loaded.report,
            loaded_source_state,
        )?;
        return install_loaded_document(host, state, bound_path, open_in_normal_mode);
    }
    install_loaded_document(host, state, path.to_path_buf(), open_in_normal_mode)
}

fn install_loaded_document(
    host: &mut WidgetHostNative,
    mut state: EditorState,
    bound_path: PathBuf,
    open_in_normal_mode: bool,
) -> Result<Option<PathBuf>, DocumentOpenError> {
    set_file_name_display(&mut state, Some(&bound_path));
    state.clear_selection();
    state.cad_open_part();
    eprintln!(
        "[open] {} active-page top-level nodes",
        state.active_children().len()
    );
    if !host.replace_editor_state(state) {
        return Ok(None);
    }
    if open_in_normal_mode && host.editor_state().cad.is_none() {
        open_loaded_normal_workspace(host);
    }
    host.editor_state_mut().mark_saved_revision();
    host.force_rotate_layer_panel_owner();
    host.mark_editor_state_dirty();
    host.arm_missing_fonts_detection();
    Ok(Some(bound_path))
}

pub(crate) fn install_legacy_open(
    app: &mut crate::DesktopApp,
    mut pending: crate::file_dialog::PendingLegacyOpen,
    choice: Option<crate::message_dialog::Choice>,
) -> bool {
    if !app.host.gate_collaboration_action(
        op_editor_core::CollabGateAction::ReplaceDocument,
        op_editor_core::CollabEditSource::User,
    ) {
        return false;
    }
    let bound_path = match crate::legacy_op_upgrade::apply_upgrade_choice(
        &mut pending.state,
        &pending.source_path,
        &pending.report,
        pending.loaded_source_state,
        choice,
    ) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("[open] {error}");
            show_error_dialog(
                &app.host,
                ErrorKind::Open,
                Some(&pending.source_path),
                &error.to_string(),
            );
            return false;
        }
    };
    match install_loaded_document(
        &mut app.host,
        pending.state,
        bound_path.clone(),
        pending.open_in_normal_mode,
    ) {
        Ok(Some(bound_path)) => {
            fit_loaded_document(&mut app.host, app.window.as_ref());
            crate::settings_io::touch_recent(&mut app.host, &bound_path);
            app.current_path = Some(bound_path);
            refresh_title(&app.current_path, app.window.as_ref());
            true
        }
        _ => false,
    }
}

/// Reopen existing work without inventing a generation or carrying the
/// previous document's brief, task family, selection, or running state.
fn open_loaded_normal_workspace(host: &mut WidgetHostNative) {
    let now_ms = host.now_ms();
    let state = host.editor_state_mut();
    op_editor_core::work_identity::open_for_reading(state, now_ms);
    let ui = &mut state.editor_ui;
    ui.entry_surface = op_editor_core::EntrySurface::Home;
    ui.workspace.view = op_editor_core::WorkspaceView::default_for(ui.workspace.family);
    ui.workspace.previous_tool = Some(state.tool);
    ui.enter_chat_tab();
    state.tool = op_editor_core::Tool::Hand;
}

/// Finish File ▸ Open after the native picker returns a path.
pub fn handle_open(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
    path: PathBuf,
) -> bool {
    match load_into_host(host, &path) {
        Ok(Some(bound_path)) => {
            fit_loaded_document(host, window);
            crate::settings_io::touch_recent(host, &bound_path);
            *current_path = Some(bound_path);
            refresh_title(current_path, window);
            true
        }
        Ok(None) => false,
        Err(e) => {
            eprintln!("[open] {e}");
            show_error_dialog(host, ErrorKind::Open, Some(&path), &e.to_string());
            false
        }
    }
}

/// Open a drag/drop or file-association path without a picker.
pub fn open_path(
    host: &mut WidgetHostNative,
    path: PathBuf,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
) -> bool {
    match load_into_host(host, &path) {
        Ok(Some(bound_path)) => {
            fit_loaded_document(host, window);
            crate::settings_io::touch_recent(host, &bound_path);
            *current_path = Some(bound_path);
            refresh_title(current_path, window);
            true
        }
        Ok(None) => false,
        Err(e) => {
            eprintln!("[open] {e}");
            show_error_dialog(host, ErrorKind::Open, Some(&path), &e.to_string());
            false
        }
    }
}

/// Build the layout-resolved scene from the live editor state and
/// dispatch its configured export format to `path`.
///
/// Reports `op_host_services::export::ExportError` — the reason the export
/// core already classified. The only consumer renders it through `Display`
/// (stderr line + the native error dialog's detail body), which is
/// transparent, so the text the user sees is unchanged.
/// Name the export save dialog opens pre-filled with:
/// `<document>-<node>.<ext>`, from the shared derivation the browser
/// download also uses, so the same document and selection produce the
/// same file name on either host.
pub(crate) fn export_dialog_default_name(state: &EditorState) -> String {
    op_editor_core::export_name::default_export_file_name(state)
}

fn export_editor_state_to_path(
    state: &EditorState,
    path: &std::path::Path,
) -> Result<(), op_host_services::export::ExportError> {
    op_host_services::export::export_editor_state_to_path(
        state,
        &op_host_services::export::EditorExportScope::Configured,
        path,
    )
}

/// Route a `FileAction` raised by the file-menu dispatcher to the
/// matching dialog flow. The returned [`ActionOutcome`] tells the
/// runner which post-action bookkeeping to run — see its variant
/// docs.
/// Open a recent file whose path was already resolved by the caller.
/// `DesktopApp::run_file_action` captures the path BEFORE draining background
/// saves (a finishing Save As reorders `recent_files` via `touch_recent`), so
/// a reordered list can never redirect the selection to another entry.
pub(crate) fn new_document(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
) -> ActionOutcome {
    if !host.gate_collaboration_action(
        op_editor_core::CollabGateAction::ReplaceDocument,
        op_editor_core::CollabEditSource::User,
    ) {
        return ActionOutcome::Noop;
    }
    let mut state = EditorState::starter();
    preserve_app_preferences(host.editor_state(), &mut state);
    state.editor_ui.home.hide();
    if !host.replace_editor_state(state) {
        return ActionOutcome::Noop;
    }
    let (vw, vh) = viewport_size_for_window(window);
    host.fit_content_to_viewport(vw, vh);
    host.editor_state_mut().mark_saved_revision();
    // Fresh starter document restarts at revision 0 / page 0 — rotate the
    // LayerPanel cache owner so the next paint rebuilds (same aliasing as
    // the Open path).
    host.force_rotate_layer_panel_owner();
    host.mark_editor_state_dirty();
    *current_path = None;
    refresh_title(current_path, window);
    ActionOutcome::Saved
}

pub(crate) fn open_recent_path(
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
    path: &std::path::Path,
) -> ActionOutcome {
    match load_into_host(host, path) {
        Ok(Some(bound_path)) => {
            fit_loaded_document(host, window);
            crate::settings_io::touch_recent(host, &bound_path);
            *current_path = Some(bound_path);
            refresh_title(current_path, window);
            ActionOutcome::Saved
        }
        Ok(None) => ActionOutcome::Noop,
        Err(e) => {
            // File missing / parse failure → tell the user and
            // drop the stale entry from recents.
            eprintln!("[open-recent] {e}; pruning {}", path.display());
            show_error_dialog(host, ErrorKind::Open, Some(path), &e.to_string());
            let path_s = path.to_string_lossy();
            host.editor_state_mut()
                .editor_ui
                .recent_files
                .retain(|r| r.path != path_s.as_ref());
            host.mark_editor_state_dirty();
            ActionOutcome::Noop
        }
    }
}

pub fn run_action(
    action: op_editor_core::editor_ui_state::FileAction,
    host: &mut WidgetHostNative,
    current_path: &mut Option<PathBuf>,
    window: Option<&winit::window::Window>,
) -> ActionOutcome {
    use op_editor_core::editor_ui_state::FileAction;
    match action {
        FileAction::New => {
            if !crate::persistence_replace_guard::confirm_replace(host, current_path, window) {
                return ActionOutcome::Noop;
            }
            new_document(host, current_path, window)
        }
        FileAction::Home => {
            host.editor_state_mut().editor_ui.entry_surface = op_editor_core::EntrySurface::Home;
            host.editor_state_mut().editor_ui.home.visible = true;
            host.mark_editor_state_dirty();
            ActionOutcome::Noop
        }
        FileAction::Open => {
            // `DesktopApp::run_file_action` confirms, then starts the async
            // picker. Direct `run_action` callers must not block on rfd.
            if !crate::persistence_replace_guard::confirm_replace(host, current_path, window) {
                return ActionOutcome::Noop;
            }
            ActionOutcome::Noop
        }
        FileAction::Save => handle_save(host, current_path, window).into_action_outcome(),
        FileAction::SaveAs => handle_save_as(host, current_path, window).into_action_outcome(),
        FileAction::ExportImage => {
            // main.rs intercepts ExportImage to open the picker; this
            // fallback keeps external callers working.
            host.editor_state_mut().editor_ui.open_export_dialog();
            host.mark_editor_state_dirty();
            ActionOutcome::Noop
        }
        FileAction::ExportGlb
        | FileAction::ExportImageConfirm
        | FileAction::ExportMotionConfirm
        | FileAction::ExportDeckPdfSelection
        | FileAction::ExportAllFrames
        | FileAction::ExportSlideshowHtml
        | FileAction::ExportPptx
        | FileAction::Share => {
            // `DesktopApp::run_file_action` starts the async picker.
            ActionOutcome::Noop
        }
        FileAction::OpenRecent(i) => {
            let Some(path) = host
                .editor_state()
                .editor_ui
                .recent_files
                .get(i)
                .map(|entry| PathBuf::from(&entry.path))
            else {
                return ActionOutcome::Noop;
            };
            {
                if !crate::persistence_replace_guard::confirm_replace(host, current_path, window) {
                    return ActionOutcome::Noop;
                }
                open_recent_path(host, current_path, window, &path)
            }
        }
        FileAction::ClearRecent => {
            host.editor_state_mut().editor_ui.recent_files.clear();
            host.mark_editor_state_dirty();
            ActionOutcome::Noop
        }
        FileAction::ImportHtml => {
            if !host.gate_collaboration_action(
                op_editor_core::CollabGateAction::ReplaceDocument,
                op_editor_core::CollabEditSource::Import,
            ) {
                return ActionOutcome::Noop;
            }
            // `DesktopApp::run_file_action` starts the async picker; the
            // poller calls `begin_html_import` after a path is chosen.
            ActionOutcome::Noop
        }
        FileAction::ImportFigma => {
            if !host.gate_collaboration_action(
                op_editor_core::CollabGateAction::ReplaceDocument,
                op_editor_core::CollabEditSource::Import,
            ) {
                return ActionOutcome::Noop;
            }
            // `DesktopApp::run_file_action` starts the async picker; the
            // poller calls `begin_figma_import` after a path is chosen.
            ActionOutcome::Noop
        }
        FileAction::FinishFigmaImport(selection) => ActionOutcome::FigmaImportSelection(selection),
        FileAction::ImportImageOrSvg | FileAction::PickFillImage | FileAction::RelinkImage => {
            // `DesktopApp::run_file_action` starts the async picker.
            ActionOutcome::Noop
        }
    }
}

// `import_figma_into_host` (synchronous parse) was retired in favour
// of `figma_import_session::spawn_approved`, which moves the parse to a worker
// thread and pumps the result back through a channel each frame.

pub(crate) fn refresh_title(
    current_path: &Option<PathBuf>,
    window: Option<&winit::window::Window>,
) {
    let Some(window) = window else { return };
    let title = match current_path.as_ref().and_then(|p| p.file_name()) {
        Some(name) => format!(
            "{} — {}",
            name.to_string_lossy(),
            op_editor_ui::PRODUCT_NAME
        ),
        None => op_editor_ui::PRODUCT_NAME.to_string(),
    };
    window.set_title(&title);
}

pub(crate) fn finish_export_glb(
    host: &mut WidgetHostNative,
    result: crate::file_dialog::DialogResult,
) {
    let crate::file_dialog::DialogResult::Path(path) = result else {
        return;
    };
    use op_host_services::export::{self, EditorExportScope};
    if let Err(e) =
        export::export_editor_state_to_path(host.editor_state(), &EditorExportScope::Glb, &path)
    {
        show_error_dialog(host, ErrorKind::Export, Some(&path), &e.to_string());
    }
}

pub(crate) fn finish_export_image(
    host: &mut WidgetHostNative,
    snapshot: &crate::file_dialog::ExportImageSnapshot,
    result: crate::file_dialog::DialogResult,
) {
    let crate::file_dialog::DialogResult::Path(path) = result else {
        return;
    };
    let Some(index) = snapshot.page.resolve_index(host.editor_state()) else {
        show_error_dialog(
            host,
            ErrorKind::Export,
            Some(&path),
            "the captured export page is no longer in the document",
        );
        return;
    };
    let live_format = host.editor_state().editor_ui.export_format;
    let live_scale = host.editor_state().editor_ui.export_scale;
    let live_page = host.editor_state().ui.active_page_index;
    let live_selection = host.editor_state().selection.clone();
    let _ = host.editor_state_mut().set_active_page(index);
    {
        let state = host.editor_state_mut();
        state.editor_ui.export_format = snapshot.format;
        state.editor_ui.export_scale = snapshot.scale;
        state.selection = snapshot.selection.clone();
    }
    let export_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        export_editor_state_to_path(host.editor_state(), &path)
    }));
    {
        let state = host.editor_state_mut();
        let _ = state.set_active_page(live_page);
        state.editor_ui.export_format = live_format;
        state.editor_ui.export_scale = live_scale;
        state.selection = live_selection;
    }
    match export_result {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("[export-image] {e}");
            show_error_dialog(host, ErrorKind::Export, Some(&path), &e.to_string());
        }
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

pub(crate) fn finish_export_motion(
    host: &mut WidgetHostNative,
    request: op_editor_core::motion_export::MotionExportRequest,
    result: crate::file_dialog::DialogResult,
) {
    let crate::file_dialog::DialogResult::Path(path) = result else {
        return;
    };
    use op_host_services::export::{self, EditorExportScope};
    let scope = EditorExportScope::Motion(request);
    if let Err(error) = export::export_editor_state_to_path(host.editor_state(), &scope, &path) {
        eprintln!("[export-motion] {error}");
        show_error_dialog(host, ErrorKind::Export, Some(&path), &error.to_string());
    }
}

pub(crate) fn finish_export_deck_pdf(
    host: &mut WidgetHostNative,
    boards: &[String],
    result: crate::file_dialog::DialogResult,
) {
    let crate::file_dialog::DialogResult::Path(path) = result else {
        return;
    };
    let export_result =
        op_host_services::export_pdf::export_deck_pdf_boards(host.editor_state(), &path, boards);
    if let Err(e) = export_result {
        eprintln!("[export-deck-pdf-selection] {e}");
        show_error_dialog(host, ErrorKind::Export, Some(&path), &e.to_string());
    }
}

/// Pop a native error dialog. Used by Open / Save / Export when the
/// underlying IO or parse step fails.
fn show_error_dialog(
    host: &WidgetHostNative,
    kind: ErrorKind,
    path: Option<&std::path::Path>,
    detail: &str,
) {
    let locale = host.editor_state().editor_ui.locale;
    let (title_key, lead_key) = match kind {
        ErrorKind::Open => ("dialog.openErrorTitle", "dialog.openErrorLead"),
        ErrorKind::Save => ("dialog.saveErrorTitle", "dialog.saveErrorLead"),
        ErrorKind::Export => ("dialog.exportErrorTitle", "dialog.exportErrorLead"),
    };
    let mut body = op_i18n::translate(locale, lead_key).to_string();
    if let Some(p) = path {
        body.push_str("\n\n");
        body.push_str(&p.display().to_string());
    }
    body.push_str("\n\n");
    body.push_str(detail);
    crate::message_dialog::alert(
        op_i18n::translate(locale, title_key),
        &body,
        rfd::MessageLevel::Error,
    );
}

/// Public re-export of the native error dialog — used by the
/// background Figma import session (`figma_import_session::pump`) to
/// pop the same OS dialog the synchronous error path uses.
pub fn show_error_dialog_public(
    host: &WidgetHostNative,
    kind: ErrorKind,
    path: Option<&std::path::Path>,
    detail: &str,
) {
    show_error_dialog(host, kind, path, detail)
}

#[cfg(test)]
#[path = "persistence_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "persistence_open_mode_tests.rs"]
mod open_mode_tests;
