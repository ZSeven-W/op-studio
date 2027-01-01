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

#[test]
fn stale_save_as_drop_clears_pending_close() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/stale-save-as-close.op"));
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(app.start_save_as(SaveAsAfter::CloseWindow));
    assert!(app.pending_close_after_save);
    assert!(app
        .host
        .replace_editor_state(op_editor_core::EditorState::new()));
    app.poll_file_dialog();
    assert!(
        !app.pending_close_after_save,
        "dropping a stale CloseWindow Save As must clear pending_close_after_save"
    );
}

#[test]
fn busy_dialog_does_not_overwrite_prompt_revision() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/busy-prompt-revision.op"));
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::Cancel));
    assert!(!app.confirm_close());
    let captured = app.file_dialogs.prompt_revision;
    assert!(captured.is_some());
    app.host.editor_state_mut().mark_document_changed();
    assert!(!app.confirm_close());
    assert_eq!(
        app.file_dialogs.prompt_revision, captured,
        "a refused second prompt must leave the active revision baseline unchanged"
    );
    assert!(!crate::persistence_replace_guard::confirm_replace_for_app(
        &mut app,
        ReplaceFollowUp::New,
    ));
    assert_eq!(app.file_dialogs.prompt_revision, captured);
}

#[test]
fn renewed_close_guard_that_returns_true_continues_dont_save() {
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(PathBuf::from("/tmp/renewed-close-guard.op"));
    app.host.editor_state_mut().mark_document_changed();
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::No));
    assert!(!app.confirm_close());
    app.host.editor_state_mut().mark_document_changed();
    app.host.editor_state_mut().mark_saved_revision();
    assert!(!app.document_is_dirty());
    app.poll_file_dialog();
    assert!(
        app.file_dialogs.exit_after_close_prompt,
        "Don't Save must continue when the renewed close guard approves immediately"
    );
}

#[test]
fn update_prompt_is_not_marked_shown_when_host_is_busy() {
    let mut app = crate::DesktopApp::new(None);
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(app.start_open_document_dialog());
    app.host.editor_state_mut().editor_ui.update_status = op_editor_core::UpdateStatus::Available {
        version: "9.9.9".into(),
    };
    app.poll_update_probe();
    assert!(
        !app.update_prompt_shown,
        "a busy dialog host must not consume the update offer"
    );
    app.poll_file_dialog();
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::No));
    app.poll_update_probe();
    assert!(app.update_prompt_shown);
    assert!(app.file_dialogs.is_pending());
}

#[test]
fn audio_picker_completion_does_not_clobber_an_active_job() {
    let mut app = crate::DesktopApp::new(None);
    crate::voiceover_host::install_dummy_audio_job(&mut app);
    assert!(crate::voiceover_host::audio_job_is_active(&app));
    let generation = app.host.editor_state().document_generation();
    crate::voiceover_host::finish_import_audio(
        &mut app,
        op_editor_core::audio_request::NativeAudioRequest {
            document_generation: generation,
            node_id: "n".into(),
            text: None,
            provider: None,
            start_ms: 0,
            trigger: jian_core::motion::ClipTrigger::Mount,
        },
        DialogResult::Path(PathBuf::from("/tmp/already-running.wav")),
    );
    assert!(
        crate::voiceover_host::audio_job_is_active(&app),
        "picker completion must keep the in-flight audio job"
    );
}

#[test]
fn linux_start_message_copies_alert_before_moving_request() {
    let src = include_str!("file_dialog.rs");
    let block = src
        .split("spawn_linux_message")
        .next()
        .expect("linux spawn prefix");
    assert!(
        block.contains("let alert = request.alert;"),
        "Linux fallback must copy request.alert before spawn_linux_message moves request"
    );
}

#[test]
fn queued_alert_waits_until_the_active_dialog_finishes() {
    let mut app = crate::DesktopApp::new(None);
    app.bind_dialog_context();
    app.file_dialogs.set_test_result(DialogResult::Cancelled);
    assert!(app.start_open_document_dialog());
    crate::message_dialog::alert("queued", "later", rfd::MessageLevel::Info);
    assert_eq!(app.file_dialogs.queued_alerts.len(), 1);
    app.file_dialogs.set_test_alert(true);
    app.poll_file_dialog();
    assert!(
        app.file_dialogs.queued_alerts.is_empty(),
        "queued alert must start after the picker completes"
    );
    assert!(app.file_dialogs.is_pending());
}

#[test]
fn saved_outgoing_document_installs_legacy_upgrade_after_guard_approves() {
    let mut app = crate::DesktopApp::new(None);
    app.bind_dialog_context();
    let parked_path = PathBuf::from("/tmp/legacy-upgrade-saved-outgoing.op");
    let outgoing_revision = app.host.editor_state().document_revision();
    app.file_dialogs.pending_legacy_open = Some(crate::file_dialog::PendingLegacyOpen {
        state: op_editor_core::EditorState::new(),
        source_path: parked_path.clone(),
        report: op_host_services::doc_io::DocumentLoadReport::default(),
        loaded_source_state: crate::figma_import_session::capture_output_state(&parked_path)
            .expect("missing parked path is a valid output snapshot"),
        open_in_normal_mode: false,
        outgoing_identity: app.live_document_identity(),
        outgoing_revision,
    });
    app.host.editor_state_mut().mark_document_changed();
    app.host.editor_state_mut().mark_saved_revision();
    assert!(!app.document_is_dirty());
    assert_ne!(
        app.host.editor_state().document_revision(),
        outgoing_revision,
        "saved edits must move the live revision off the parked baseline"
    );
    app.file_dialogs
        .set_test_choice(Some(crate::message_dialog::Choice::Cancel));
    assert!(app.file_dialogs.start_message(
        None,
        DialogPurpose::LegacyUpgrade,
        crate::message_dialog::message_dialog_async::MessageRequest {
            title: "t".into(),
            body: "b".into(),
            level: rfd::MessageLevel::Info,
            buttons: None,
            alert: false,
        },
    ));
    app.poll_file_dialog();
    assert_eq!(
        app.current_path.as_deref(),
        Some(parked_path.as_path()),
        "a clean outgoing document must install the parked upgrade after the guard approves"
    );
    assert!(app.file_dialogs.pending_legacy_open.is_none());
    assert!(app.file_dialogs.pending_legacy_choice.is_none());
}
