//! Regression cases for delayed native dialog completions.

use crate::file_dialog::{DialogPurpose, DialogResult, PendingLegacyOpen};
use crate::message_dialog::Choice;
use crate::DesktopApp;
use op_editor_core::{EditorState, NodeId};
use std::path::PathBuf;

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
        std::fs::create_dir_all(&root).unwrap();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = root.join(format!("op-dialog-test-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn moved_app_releases_binding() {
    let mut app = DesktopApp::new(None);
    app.bind_dialog_context();
    drop(Box::new(app));
    // Inspect only the slot, never dereference the old pointer.
    assert!(
        !super::BOUND_HOST.with(|slot| slot.borrow().is_some()),
        "binding retained after the moved owner dropped"
    );
}

#[test]
fn close_after_queued_alert() {
    let mut app = DesktopApp::new(None);
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs.set_test_choice(Some(Choice::No));
    assert!(!app.confirm_close());
    crate::message_dialog::alert("queued", "info", rfd::MessageLevel::Info);
    app.file_dialogs.set_test_alert(true);
    app.poll_file_dialog();
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::Alert)
    ));
    assert!(!app.take_exit_after_close_save());
    app.host.editor_state_mut().mark_document_changed();
    app.poll_file_dialog();
    assert!(app.prompt_has_newer_edits() && app.document_is_dirty());
    assert!(
        !app.take_exit_after_close_save(),
        "exited on a dirty revision newer than the decision"
    );
}

#[test]
fn figma_retry() {
    let mut app = DesktopApp::new(None);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../op-editor-core/assets/scene_templates/coffee-order-app.fig");
    assert!(path.with_extension("op").is_file());
    app.file_dialogs.set_test_choice(Some(Choice::Cancel));
    app.begin_figma_import_async(path.clone());
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::FigmaOverwrite { .. })
    ));
    assert!(app.host.replace_editor_state(EditorState::new()));
    app.poll_file_dialog();
    assert!(!app.file_dialogs.is_pending());
    app.begin_figma_import_async(path.clone());
    assert!(
        matches!(
            app.file_dialogs.active_purpose(),
            Some(DialogPurpose::FigmaOverwrite { .. })
        ),
        "retry suppressed, pending path {:?}",
        app.file_dialogs.pending_figma_path
    );
}

#[test]
fn frame_scope() {
    let mut app = DesktopApp::new(None);
    let fixture = FixtureDir::new();
    let dir = fixture.0.join("batch");
    std::fs::create_dir_all(&dir).unwrap();
    let doc = jian_ops_schema::load_str(r##"{"version":"1.0.0","children":[
        {"type":"frame","id":"a","name":"A","x":0,"y":0,"width":40,"height":40,"fill":[{"type":"solid","color":"#ff0000"}]},
        {"type":"frame","id":"b","name":"B","x":100,"y":0,"width":40,"height":40,"fill":[{"type":"solid","color":"#00ff00"}]},
        {"type":"frame","id":"c","name":"C","x":200,"y":0,"width":40,"height":40,"fill":[{"type":"solid","color":"#0000ff"}]}
    ]}"##).unwrap().value;
    assert!(app
        .host
        .replace_editor_state(EditorState::from_document(doc)));
    app.host.editor_state_mut().selection.set = vec![NodeId::new("a"), NodeId::new("b")];
    app.host.editor_state_mut().selection.anchor = NodeId::new("a");
    assert_eq!(
        op_editor_core::export_batch::plan_frame_exports(app.host.editor_state(), "png").len(),
        2
    );
    app.file_dialogs
        .set_test_result(DialogResult::Path(dir.clone()));
    crate::persistence_export_batch::start_export_all_frames(&mut app);
    assert!(app.file_dialogs.is_pending());
    app.host.editor_state_mut().clear_selection();
    app.file_dialogs.set_test_alert(true);
    app.poll_file_dialog();
    let (_, message) = app.file_dialogs.pending_alert_text.as_ref().unwrap();
    // A headless renderer may report an allocation error for every attempted PNG.
    let extra = dir.join("03-C.png").exists() || message.contains("03-C.png");
    assert!(!extra, "attempted an unexpected third frame: {message}");
}

#[test]
fn legacy_after_sharing() {
    let mut app = DesktopApp::new(None);
    let fixture = FixtureDir::new();
    let source = fixture.0.join("Old.op");
    let before = r#"{"version":"1.0","children":[{"type":"path","id":"p","geometry":"M0 0L1 1"}]}"#;
    std::fs::write(&source, before).unwrap();
    let loaded = op_host_services::doc_io::load_editor_state_with_report(
        &source,
        op_editor_core::Locale::EnUs,
    )
    .unwrap();
    assert!(loaded.report.needs_schema_upgrade());
    app.bind_dialog_context();
    app.file_dialogs.set_test_choice(Some(Choice::Yes));
    assert!(crate::legacy_op_upgrade::start_upgrade_prompt(
        &loaded.state,
        &source
    ));
    app.file_dialogs.pending_legacy_open = Some(PendingLegacyOpen {
        state: loaded.state,
        report: loaded.report,
        source_path: source.clone(),
        loaded_source_state: crate::figma_import_session::capture_output_state(&source).unwrap(),
        open_in_normal_mode: false,
        outgoing_identity: app.live_document_identity(),
        outgoing_revision: app.host.editor_state().document_revision(),
    });
    assert!(app
        .host
        .editor_state_mut()
        .editor_ui
        .collab
        .set_authenticated_session(
            op_editor_core::CollabConnectionPhase::Active,
            op_editor_core::AuthenticatedCollabSession {
                session_name: "Shared".into(),
                role: op_editor_core::CollabUiRole::Editor,
                share_endpoint: None
            },
            Vec::new()
        ));
    let identity = app.live_document_identity();
    app.poll_file_dialog();
    assert_eq!(identity, app.live_document_identity());
    assert_ne!(app.current_path.as_ref(), Some(&source));
    assert_eq!(
        std::fs::read_to_string(source).unwrap(),
        before,
        "opening was refused but the file on disk was already replaced"
    );
}

#[test]
fn post_pull_during_other_git_prompt() {
    use crate::git_host::GitReloadFollowUp;
    let mut app = DesktopApp::new(None);
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs.set_test_choice(Some(Choice::Cancel));
    assert!(
        !app.confirm_document_reload(GitReloadFollowUp::SwitchBranch {
            name: "topic".into()
        })
    );
    assert!(app.file_dialogs.is_pending());
    app.request_post_pull_reload(true);
    app.poll_file_dialog();
    assert!(
        matches!(
            app.file_dialogs.active_purpose(),
            Some(DialogPurpose::ConfirmReload {
                follow_up: GitReloadFollowUp::PostPullReload
            })
        ),
        "cancelling a branch switch also lost the pull reload"
    );
}

#[test]
fn deleted_page() {
    use op_editor_core::editor_ui_state::FileAction;
    let mut app = DesktopApp::new(None);
    let doc = jian_ops_schema::load_str(r##"{"version":"1.0.0","pages":[
        {"id":"aa","name":"A","children":[{"type":"frame","id":"first","name":"First","x":0,"y":0,"width":40,"height":40,"fill":[{"type":"solid","color":"#ff0000"}]}]},
        {"id":"bb","name":"B","children":[{"type":"frame","id":"second","name":"Second","x":0,"y":0,"width":120,"height":120,"fill":[{"type":"solid","color":"#00ff00"}]}]}
    ]}"##).unwrap().value;
    let mut state = EditorState::from_document(doc);
    state.clear_selection();
    state.editor_ui.export_format = op_editor_core::ExportFormat::Svg;
    assert!(state.set_active_page(0));
    assert!(app.host.replace_editor_state(state));
    let fixture = FixtureDir::new();
    let target = fixture.0.join("First.svg");
    std::fs::write(&target, "previous content").unwrap();
    app.file_dialogs
        .set_test_result(DialogResult::Path(target.clone()));
    app.try_start_picker_action(FileAction::ExportImageConfirm);
    assert!(app.file_dialogs.is_pending());
    let id = app.live_document_identity();
    assert!(app.host.editor_state_mut().remove_page(0));
    app.host.editor_state_mut().mark_document_changed();
    assert_eq!(app.live_document_identity(), id);
    app.poll_file_dialog();
    let content = std::fs::read_to_string(&target).unwrap();
    assert_eq!(
        content, "previous content",
        "exported content after the source page was deleted"
    );
}

#[test]
fn figma_reprompt_cancel() {
    use crate::file_dialog::SaveAsAfter;
    use crate::persistence_replace_guard::ReplaceFollowUp;
    let mut app = DesktopApp::new(None);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../op-editor-core/assets/scene_templates/coffee-order-app.fig");
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs.set_test_choice(Some(Choice::No));
    app.begin_figma_import_async(path.clone());
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::FigmaOverwrite { .. })
    ));
    app.file_dialogs.set_test_choice(Some(Choice::Yes));
    app.poll_file_dialog();
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::ConfirmReplace {
            follow_up: ReplaceFollowUp::FigmaImport(_)
        })
    ));
    let fixture = FixtureDir::new();
    app.file_dialogs
        .set_test_result(DialogResult::Path(fixture.0.join("SaveAs.op")));
    app.poll_file_dialog();
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::SaveAs {
            after: SaveAsAfter::OpenDocument
        })
    ));
    app.poll_file_dialog();
    assert!(app.save_session.is_active());
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs.set_test_choice(Some(Choice::Cancel));
    assert!(app.finish_background_saves());
    assert!(matches!(
        app.file_dialogs.active_purpose(),
        Some(DialogPurpose::ConfirmReplace {
            follow_up: ReplaceFollowUp::FigmaImport(_)
        })
    ));
    app.poll_file_dialog();
    assert!(!app.file_dialogs.is_pending());
    app.begin_figma_import_async(path);
    assert!(
        matches!(
            app.file_dialogs.active_purpose(),
            Some(DialogPurpose::FigmaOverwrite { .. })
        ),
        "retry refused after cancel: {:?}",
        app.pending_replace_after_save
    );
}

#[test]
fn drain_opened_files_waits_for_the_window() {
    let mut app = DesktopApp::new(None);
    assert!(app.window.is_none());
    assert!(!app.drain_opened_files());
}
