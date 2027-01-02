use crate::file_dialog::DialogResult;
use crate::message_dialog::Choice;
use op_editor_core::editor_ui_state::FileAction;
use op_host_services::doc_io::ActionOutcome;
use std::path::PathBuf;

fn desktop_op_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../op-editor-core/assets/scene_templates/coffee-order-app.op")
}

fn dirty_untitled_app() -> crate::DesktopApp {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = None;
    app.host.editor_state_mut().mark_document_changed();
    assert!(app.document_is_dirty());
    app
}

#[test]
fn cancelled_open_leaves_current_path_unchanged() {
    let mut app = crate::DesktopApp::new(None);
    let before = Some(PathBuf::from("/tmp/already-open.op"));
    app.current_path = before.clone();
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert_eq!(app.run_file_action(FileAction::Open), ActionOutcome::Noop);
    app.poll_file_dialog();
    assert_eq!(app.current_path, before);
}

#[test]
fn open_poll_loads_existing_desktop_op_fixture() {
    let fixture = desktop_op_fixture();
    assert!(
        fixture.is_file(),
        "missing desktop .op fixture {}",
        fixture.display()
    );
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/already-open.op"));
    app.file_dialogs
        .set_test_result(DialogResult::Path(fixture.clone()));
    assert_eq!(app.run_file_action(FileAction::Open), ActionOutcome::Noop);
    assert_eq!(
        app.current_path,
        Some(PathBuf::from("/tmp/already-open.op")),
        "picker completion must wait for poll"
    );
    app.poll_file_dialog();
    assert_eq!(app.current_path.as_deref(), Some(fixture.as_path()));
}

#[test]
fn untitled_save_as_cancel_does_not_change_current_path() {
    let mut app = dirty_untitled_app();
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(app.request_background_save_as());
    app.poll_file_dialog();
    assert_eq!(app.current_path, None);
}

#[test]
fn untitled_close_save_cancel_clears_pending_close_and_keeps_running() {
    let mut app = dirty_untitled_app();
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(!app.confirm_close_with(|_, _, _| Some(Choice::Yes)));
    assert!(app.file_dialogs.pending_close_after_save);
    app.poll_file_dialog();
    assert!(
        !app.file_dialogs.pending_close_after_save,
        "cancelled untitled close-save must clear pending_close_after_save"
    );
    assert!(!app.take_exit_after_close_save());
    assert_eq!(app.current_path, None);
    assert!(app.document_is_dirty());
}

#[test]
fn untitled_git_reload_save_cancel_does_not_run_git_action() {
    let mut app = dirty_untitled_app();
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(!app
        .confirm_document_reload_with(crate::git_host::GitReloadFollowUp::Pull, |_, _, _| {
            Some(Choice::Yes)
        },));
    assert_eq!(
        app.file_dialogs.pending_git_reload_follow_up,
        Some(crate::git_host::GitReloadFollowUp::Pull)
    );
    app.poll_file_dialog();
    assert_eq!(app.file_dialogs.pending_git_reload_follow_up, None);
    assert!(
        app.git_pull_job.is_none(),
        "cancelled Save As must not pull"
    );
    assert_eq!(app.current_path, None);
    assert!(app.document_is_dirty());
}

#[test]
fn untitled_git_reload_save_resumes_track_and_open() {
    let fixture = desktop_op_fixture();
    assert!(fixture.is_file(), "missing desktop .op fixture");
    let save_path = std::env::temp_dir().join(format!(
        "op-git-save-as-{}-{}.op",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut app = dirty_untitled_app();
    app.file_dialogs
        .set_test_result(DialogResult::Path(save_path.clone()));
    assert!(!app.confirm_document_reload_with(
        crate::git_host::GitReloadFollowUp::TrackAndOpen {
            path: fixture.to_string_lossy().into_owned(),
        },
        |_, _, _| Some(Choice::Yes),
    ));
    app.poll_file_dialog();
    assert!(app.finish_background_saves());
    assert_eq!(app.file_dialogs.pending_git_reload_follow_up, None);
    assert_eq!(
        app.current_path.as_deref(),
        Some(fixture.as_path()),
        "successful untitled Git Save As must resume track-and-open"
    );
    let _ = std::fs::remove_file(&save_path);
}

#[test]
fn dirty_merge_resolution_dont_save_restores_pending_before_reentry() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/op-merge-resolve-dirty.op"));
    app.host.editor_state_mut().mark_document_changed();
    assert!(app.document_is_dirty());
    app.host
        .editor_state_mut()
        .editor_ui
        .git_panel
        .merge_resolve = Some(op_editor_core::MergeResolveState {
        branch: "feature".into(),
        files: Vec::new(),
    });
    app.file_dialogs.set_test_choice(Some(Choice::No));
    app.host
        .editor_state_mut()
        .editor_ui
        .git_panel
        .pending_action = Some(op_editor_core::GitPanelAction::ApplyMergeResolution);
    app.drain_git_action();

    assert!(
        app.host
            .editor_state()
            .editor_ui
            .git_panel
            .merge_resolve
            .is_none(),
        "first apply takes merge_resolve off the panel"
    );
    assert!(
        app.file_dialogs.pending_merge_resolve.is_some(),
        "dirty apply parks the resolution while the reload prompt runs"
    );
    assert!(app.file_dialogs.is_pending());

    app.poll_file_dialog();

    assert!(
        app.file_dialogs.pending_merge_resolve.is_none(),
        "Don't Save must restore pending_merge_resolve before re-entry so apply can consume it"
    );
    assert!(!app.file_dialogs.is_pending(), "reload prompt completed");
}

#[test]
fn dirty_merge_resolution_untitled_save_as_cancel_restores_panel() {
    let mut app = dirty_untitled_app();
    app.host
        .editor_state_mut()
        .editor_ui
        .git_panel
        .merge_resolve = Some(op_editor_core::MergeResolveState {
        branch: "feature".into(),
        files: Vec::new(),
    });
    app.file_dialogs.set_test_choice(Some(Choice::Yes));
    app.host
        .editor_state_mut()
        .editor_ui
        .git_panel
        .pending_action = Some(op_editor_core::GitPanelAction::ApplyMergeResolution);
    app.drain_git_action();

    assert!(
        app.host
            .editor_state()
            .editor_ui
            .git_panel
            .merge_resolve
            .is_none(),
        "first apply takes merge_resolve off the panel"
    );
    assert!(app.file_dialogs.pending_merge_resolve.is_some());
    assert!(app.file_dialogs.is_pending());

    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    app.poll_file_dialog();
    assert_eq!(
        app.file_dialogs.pending_git_reload_follow_up,
        Some(crate::git_host::GitReloadFollowUp::ApplyMergeResolution)
    );
    assert!(
        app.file_dialogs.is_pending(),
        "Yes on an untitled document must start Save As"
    );

    app.poll_file_dialog();

    assert_eq!(
        app.host
            .editor_state()
            .editor_ui
            .git_panel
            .merge_resolve
            .as_ref()
            .map(|state| state.branch.as_str()),
        Some("feature"),
        "cancelled untitled Save As must restore the resolution view"
    );
    assert!(app.file_dialogs.pending_merge_resolve.is_none());
    assert_eq!(app.file_dialogs.pending_git_reload_follow_up, None);
    assert_eq!(app.current_path, None);
    assert!(app.document_is_dirty());
    assert!(!app.file_dialogs.is_pending());
}
