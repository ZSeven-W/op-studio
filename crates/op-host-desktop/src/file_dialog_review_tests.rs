//! Regression tests for the async dialog review fixes.

use crate::file_dialog::{DialogPurpose, DialogResult, SaveAsAfter};
use crate::persistence_replace_guard::ReplaceFollowUp;
use std::path::PathBuf;

fn desktop_op_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../op-editor-core/assets/scene_templates/coffee-order-app.op")
}

#[test]
fn dropping_desktop_app_clears_the_thread_local_dialog_binding() {
    {
        let mut app = crate::DesktopApp::new(None);
        app.bind_dialog_context();
        assert!(crate::message_dialog::with_bound_host(|_, _| ()).is_some());
    }
    assert!(
        crate::message_dialog::with_bound_host(|_, _| ()).is_none(),
        "a dropped DesktopApp must not leave a dangling dialog host pointer"
    );
}

#[test]
fn gpu_alert_completion_leaves_the_exit_flag_for_the_close_handler() {
    let mut app = crate::DesktopApp::new(None);
    app.bind_dialog_context();
    app.file_dialogs.exit_after_alert = true;
    app.file_dialogs.set_test_alert(true);
    crate::message_dialog::alert("gpu", "failed", rfd::MessageLevel::Error);
    app.poll_file_dialog();
    assert!(
        app.take_exit_after_alert(),
        "fatal GPU alerts must still exit after the alert is dismissed"
    );
}

#[test]
fn stale_open_completion_does_not_replace_a_newer_document() {
    let fixture = desktop_op_fixture();
    assert!(fixture.is_file(), "missing desktop .op fixture");
    let mut app = crate::DesktopApp::new(None);
    let kept = PathBuf::from("/tmp/kept-after-replace.op");
    app.current_path = Some(kept.clone());
    app.file_dialogs
        .set_test_result(DialogResult::Path(fixture));
    assert!(app.start_open_document_dialog());
    assert!(app
        .host
        .replace_editor_state(op_editor_core::EditorState::new()));
    app.current_path = Some(kept.clone());
    app.poll_file_dialog();
    assert_eq!(app.current_path, Some(kept));
}

#[test]
fn open_picker_reconfirms_edits_made_while_it_was_displayed() {
    let fixture = desktop_op_fixture();
    assert!(fixture.is_file(), "missing desktop .op fixture");
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/open-before-edit.op"));
    app.host.editor_state_mut().mark_saved_revision();
    app.file_dialogs
        .set_test_result(DialogResult::Path(fixture.clone()));
    assert!(app.start_open_document_dialog());
    app.host.editor_state_mut().mark_document_changed();
    app.poll_file_dialog();
    assert_eq!(
        app.current_path,
        Some(PathBuf::from("/tmp/open-before-edit.op")),
        "newer edits must re-open the replace prompt instead of loading"
    );
    assert!(app.file_dialogs.is_pending());
}

#[test]
fn close_save_as_with_newer_edits_clears_pending_close_and_reprompts() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/close-save-as.op"));
    app.pending_save_as_after = Some(SaveAsAfter::CloseWindow);
    app.pending_close_after_save = true;
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::Cancel));
    app.continue_after_save_as_write(true);
    assert!(
        !app.pending_close_after_save,
        "a later ordinary Save must not exit after newer edits blocked close"
    );
    assert!(app.file_dialogs.is_pending());
}

#[test]
fn replace_save_as_with_newer_edits_reruns_the_replacement_guard() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/replace-save-as.op"));
    app.pending_save_as_after = Some(SaveAsAfter::OpenDocument);
    app.pending_replace_after_save = Some(ReplaceFollowUp::New);
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::Cancel));
    app.continue_after_save_as_write(true);
    assert!(app.document_is_dirty());
    assert!(
        app.file_dialogs.is_pending(),
        "Save As must reconfirm before discarding newer edits"
    );
    assert_eq!(app.pending_replace_after_save, Some(ReplaceFollowUp::New));
}

#[test]
fn save_as_completion_is_ignored_after_the_document_is_replaced() {
    let mut app = crate::DesktopApp::new(None);
    let original = PathBuf::from("/tmp/save-as-original.op");
    app.current_path = Some(original.clone());
    let dest = std::env::temp_dir().join(format!(
        "op-stale-save-as-{}-{}.op",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    app.file_dialogs
        .set_test_result(DialogResult::Path(dest.clone()));
    assert!(app.start_save_as(SaveAsAfter::Stay));
    assert!(app
        .host
        .replace_editor_state(op_editor_core::EditorState::new()));
    let kept = PathBuf::from("/tmp/save-as-replacement.op");
    app.current_path = Some(kept.clone());
    app.poll_file_dialog();
    assert_eq!(app.current_path, Some(kept));
    assert!(
        !dest.exists(),
        "stale Save As must not write the new document"
    );
    let _ = std::fs::remove_file(&dest);
}

#[test]
fn dxf_finish_rechecks_edit_permission_before_import() {
    let src = include_str!("cad_files.rs");
    let finish = src
        .split("pub(crate) fn finish_import")
        .nth(1)
        .expect("finish_import");
    let gate = finish
        .find("gate_collaboration_action")
        .expect("finish_import rechecks collaboration permission");
    let import = finish
        .find("import_dxf")
        .expect("finish_import still imports");
    assert!(
        gate < import,
        "permission must be rechecked before import_dxf"
    );
}

#[test]
fn generic_font_import_refreshes_the_missing_font_prompt() {
    let src = include_str!("file_dialog_finish.rs");
    let arm = src
        .split("DialogPurpose::ImportFont =>")
        .nth(1)
        .expect("ImportFont arm");
    let arm = arm.split("DialogPurpose::").next().unwrap();
    assert!(
        arm.contains("refresh_missing_fonts_prompt"),
        "generic font import must refresh missing-font rows"
    );
}

#[test]
fn upgrade_prompt_starts_outside_the_dialog_host_borrow() {
    let src = include_str!("persistence.rs");
    let block = src
        .split("upgrade_prompt_needed")
        .nth(1)
        .expect("upgrade prompt");
    let park = block
        .find("pending_legacy_open")
        .expect("parks loaded state");
    let start = block
        .find("start_upgrade_prompt_with_locale")
        .expect("starts prompt after parking");
    assert!(park < start);
    assert!(
        !block[..start].contains("start_upgrade_prompt("),
        "prompt must not start inside the host borrow"
    );
}

#[test]
fn startup_resume_rebinds_dialogs_after_creating_the_window() {
    let src = include_str!("app_handler.rs");
    let resume = src.split("fn resumed").nth(1).expect("resumed");
    let store = resume
        .find("self.window = Some(window)")
        .expect("store window");
    let rebind = resume[store..]
        .find("self.bind_dialog_context()")
        .expect("rebind after window");
    let open = resume[store..]
        .find("self.initial_file.take()")
        .expect("startup open");
    assert!(
        rebind < open,
        "dialog context must be rebound before startup open"
    );
}

#[test]
fn linux_unavailable_question_dialogs_complete_with_none() {
    let src = include_str!("file_dialog.rs");
    let block = src
        .split("spawn_linux_message")
        .nth(1)
        .expect("linux message spawn");
    assert!(
        block.contains("DialogResult::Message(None)"),
        "question dialogs with no zenity/kdialog must complete so fallbacks run"
    );
    assert!(
        block.contains("stderr_alert"),
        "alerts without a helper tool still fall back to stderr"
    );
}

#[test]
fn document_bound_purposes_exclude_alerts_and_update_prompts() {
    assert!(!DialogPurpose::Alert.document_bound());
    assert!(!DialogPurpose::UpdateAvailable {
        version: "1".into()
    }
    .document_bound());
    assert!(DialogPurpose::SaveAs {
        after: SaveAsAfter::Stay
    }
    .document_bound());
    assert!(DialogPurpose::ImportCadDxf.mutates_document());
    assert!(DialogPurpose::ImportDesignMd.mutates_document());
}
