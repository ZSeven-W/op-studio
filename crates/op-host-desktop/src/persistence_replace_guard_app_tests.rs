use super::*;
use crate::save_session::EnqueueOutcome;
use op_editor_core::pen_node_ext::PenNodeExt as _;

fn temp_op_path(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("op-guard-{tag}-{}-{nanos}.op", std::process::id()))
}

fn start_background_snapshot_save(app: &mut crate::DesktopApp, path: &Path) {
    app.host.editor_state_mut().doc.name = Some("snapshot-name".into());
    app.host.editor_state_mut().mark_document_changed();
    assert_eq!(
        app.save_session.enqueue(
            app.host.editor_state(),
            app.host.document_epoch(),
            path.to_path_buf(),
            false,
            None,
        ),
        EnqueueOutcome::Started
    );
    assert!(app.save_session.is_active());
}

#[test]
fn ordinary_replace_drains_background_save_and_skips_prompt_when_clean_after_drain() {
    let path = temp_op_path("clean-after-drain");
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(path.clone());
    start_background_snapshot_save(&mut app, &path);

    let ok = drain_before_replace_for_app(&mut app)
        && confirm_replace_with(
            &mut app.host,
            &mut app.current_path,
            app.window.as_ref(),
            |_, _| panic!("drained clean document must not prompt"),
        );
    assert!(ok);
    assert!(!app.save_session.is_active(), "worker drained");
    assert!(
        !app.host.editor_state().is_dirty(),
        "saved baseline advanced"
    );
    assert!(path.exists(), "snapshot written to disk");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn ordinary_replace_yes_saves_newer_edits_after_drain_without_stale_overwrite() {
    let path = temp_op_path("yes-after-drain");
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(path.clone());
    start_background_snapshot_save(&mut app, &path);
    // A newer edit lands after the worker snapshot was taken.
    app.host.editor_state_mut().doc.name = Some("newer-edit".into());
    app.host.editor_state_mut().mark_document_changed();

    let mut asked = false;
    let ok = drain_before_replace_for_app(&mut app)
        && confirm_replace_with(
            &mut app.host,
            &mut app.current_path,
            app.window.as_ref(),
            |_, _| {
                asked = true;
                Some(Choice::Yes)
            },
        );
    assert!(ok);
    assert!(asked, "still dirty after drain, so user chose Yes");
    assert!(!app.save_session.is_active(), "no background worker left");

    let saved = op_host_services::doc_io::load_editor_state(&path, op_editor_core::Locale::EnUs)
        .expect("synchronously saved file loads");
    assert_eq!(saved.doc.name.as_deref(), Some("newer-edit"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn run_file_action_new_drains_background_save_before_confirm_replace() {
    let path = temp_op_path("run-action-drain");
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(path.clone());
    start_background_snapshot_save(&mut app, &path);

    // FileAction::New prompts if dirty; after the drain the saved baseline
    // catches up so New proceeds without any native dialog and replaces.
    let outcome = app.run_file_action(op_editor_core::editor_ui_state::FileAction::New);
    assert_eq!(outcome, op_host_services::doc_io::ActionOutcome::Saved);
    assert!(
        !app.save_session.is_active(),
        "worker drained by run_file_action"
    );
    assert_eq!(app.current_path, None);
    assert!(path.exists(), "background save reached disk before New");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn dropped_html_and_zip_imports_prompt_and_cancel_keeps_dirty_document() {
    for extension in ["html", "zip"] {
        let current = temp_op_path("drop-current");
        let mut app = crate::DesktopApp::new(None);
        app.current_path = Some(current.clone());
        app.host.editor_state_mut().doc.name = Some("dirty-edit".into());
        app.host.editor_state_mut().mark_document_changed();
        let revision = app.host.editor_state().revision;

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let drop_path = std::env::temp_dir().join(format!(
            "op-drop-import-{}-{nanos}.{extension}",
            std::process::id()
        ));
        let target = drop_path.clone();
        let mut prompted = false;
        let started = app.begin_html_import_with(drop_path, |app, target_arg| {
            assert_eq!(target_arg, target.as_path());
            confirm_external_open_for_app_with(app, target_arg, |_, _| {
                prompted = true;
                Some(Choice::Cancel)
            })
        });

        assert!(!started, ".{extension} import aborted on Cancel");
        assert!(prompted, "dirty document prompted for .{extension}");
        assert!(
            app.current_html_import.is_none(),
            "no import session started"
        );
        assert_eq!(app.host.editor_state().revision, revision);
        assert!(app.host.editor_state().is_dirty(), "edits preserved");
        assert_eq!(app.current_path, Some(current));
    }
}

#[test]
fn dropped_figma_import_prompts_before_spawning_worker() {
    let dir = std::env::temp_dir().join(format!("op-fig-drop-guard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    // Unique file stem so no adjacent .op exists and prompt_output_mode
    // picks CreateFixed without opening a native overwrite dialog.
    let fig_path = dir.join("dropped-untitled-fixture.fig");
    let mut app = crate::DesktopApp::new(None);
    app.host.editor_state_mut().doc.name = Some("dirty-fig-target".into());
    app.host.editor_state_mut().mark_document_changed();
    let revision = app.host.editor_state().revision;

    let mut prompted = false;
    let started = app.begin_figma_import_with(fig_path, |app, target| {
        confirm_external_open_for_app_with(app, target, |_, _| {
            prompted = true;
            Some(Choice::Cancel)
        })
    });
    assert!(!started, "Cancel aborts the .fig import before spawn");
    assert!(prompted, "dirty document prompted for .fig drop");
    assert!(app.current_figma_import.is_none());
    assert_eq!(app.host.editor_state().revision, revision);
    assert!(app.host.editor_state().is_dirty());

    // Don't Save consent allows the background import to start.
    let started = app
        .begin_figma_import_with(dir.join("dropped-untitled-fixture-2.fig"), |app, target| {
            confirm_external_open_for_app_with(app, target, |_, _| Some(Choice::No))
        });
    assert!(started, "Don't Save proceeds with the import");
    crate::figma_import_session::cancel(&mut app.host, &mut app.current_figma_import);
    assert!(app.current_figma_import.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

fn clean_fixture_state() -> EditorState {
    let doc = jian_ops_schema::load_str(
            r#"{"version":"1.0.0","children":[{"type":"rectangle","id":"n1","name":"Original","x":0,"y":0,"width":40,"height":40}]}"#,
        )
        .expect("fixture doc parses")
        .value;
    let mut state = EditorState::from_document(doc);
    state.mark_saved_revision();
    state
}

fn clean_host_with_fixture() -> WidgetHostNative {
    let mut host = WidgetHostNative::new();
    assert!(host.replace_editor_state(clean_fixture_state()));
    assert!(!host.editor_state().is_dirty(), "fixture starts clean");
    host
}

#[test]
fn dropped_import_while_layer_rename_active_prompts_and_keeps_rename() {
    let mut app = crate::DesktopApp::new(None);
    assert!(app.host.replace_editor_state(clean_fixture_state()));
    let node_id = op_editor_core::NodeId::new("n1");
    assert!(app
        .host
        .editor_state_mut()
        .start_rename_layer(node_id.clone()));
    assert!(app.host.editor_state_mut().rename_append(" Draft"));
    assert!(
        !app.host.editor_state().is_dirty(),
        "uncommitted draft is not yet dirty"
    );

    let target = temp_op_path("rename-drop-target");
    let mut prompted = false;
    let outcome = confirm_external_open_for_app_with(&mut app, &target, |_, _| {
        prompted = true;
        Some(Choice::Cancel)
    });

    assert!(
        prompted,
        "active layer rename must make the document dirty and prompt"
    );
    assert_eq!(outcome, ExternalOpen::Keep);
    assert!(app.host.editor_state().ui.layer_rename.is_none());
    let node =
        op_editor_core::walkers::find_node(app.host.editor_state().active_children(), &node_id)
            .expect("renamed node present");
    assert_eq!(node.base().name.as_deref(), Some("Original Draft"));
    assert!(
        app.host.editor_state().is_dirty(),
        "committed rename is preserved"
    );
}

#[test]
fn confirm_replace_commits_page_rename_before_dirty_check() {
    let mut host = clean_host_with_fixture();
    assert!(host
        .editor_state_mut()
        .add_page_with_name(Some("Second".into()))
        .is_some());
    assert!(host.editor_state_mut().start_rename_page(0));
    assert!(host.editor_state_mut().rename_append("-Renamed"));
    host.editor_state_mut().mark_saved_revision();

    let mut path = Some(PathBuf::from("/tmp/current.op"));
    let mut prompted = false;
    let ok = confirm_replace_with(&mut host, &mut path, None, |_, _| {
        prompted = true;
        Some(Choice::Cancel)
    });
    assert!(!ok, "Cancel aborts replacement");
    assert!(
        prompted,
        "uncommitted page rename prompts before replacement"
    );
    assert!(host.editor_state().ui.layer_rename.is_none());
    let page_name = &host.editor_state().doc.pages.as_ref().unwrap()[0].name;
    assert!(
        page_name.contains("-Renamed"),
        "page rename landed, got {page_name:?}"
    );
}

#[test]
fn confirm_replace_closes_inline_text_edit_before_dirty_check() {
    let doc = jian_ops_schema::load_str(
            r#"{"version":"1.0.0","children":[{"type":"text","id":"t1","name":"Title","x":0,"y":0,"width":100,"height":24,"content":"Hello"}]}"#,
        )
        .expect("text fixture parses")
        .value;
    let mut state = EditorState::from_document(doc);
    state.mark_saved_revision();
    let mut host = WidgetHostNative::new();
    assert!(host.replace_editor_state(state));
    assert!(host
        .editor_state_mut()
        .start_text_edit(op_editor_core::NodeId::new("t1")));
    assert!(host.editor_state_mut().text_edit_insert(" world", 10));
    assert!(host.editor_state().is_dirty());

    let mut path = Some(PathBuf::from("/tmp/current.op"));
    let mut prompted = false;
    let ok = confirm_replace_with(&mut host, &mut path, None, |_, _| {
        prompted = true;
        Some(Choice::Cancel)
    });
    assert!(!ok);
    assert!(prompted, "dirty text edit prompts before replacement");
    assert!(
        host.editor_state().ui.text_editing.is_none(),
        "text edit session closed"
    );
    let node = op_editor_core::walkers::find_node(
        host.editor_state().active_children(),
        &op_editor_core::NodeId::new("t1"),
    )
    .expect("text node present");
    let canonical = serde_json::to_value(node).expect("serialize node");
    assert_eq!(
        canonical.get("content").and_then(|v| v.as_str()),
        Some("Hello world")
    );
}

#[test]
fn confirm_replace_prompts_after_type_save_type_within_coalesce_window() {
    let doc = jian_ops_schema::load_str(
            r#"{"version":"1.0.0","children":[{"type":"text","id":"t1","name":"Title","x":0,"y":0,"width":100,"height":24,"content":"Hello"}]}"#,
        )
        .expect("text fixture parses")
        .value;
    let mut state = EditorState::from_document(doc);
    state.mark_saved_revision();
    let mut host = WidgetHostNative::new();
    assert!(host.replace_editor_state(state));
    let node_id = op_editor_core::NodeId::new("t1");
    assert!(host.editor_state_mut().start_text_edit(node_id.clone()));

    // Type -> save (session stays open) -> type again within 500 ms.
    assert!(host.editor_state_mut().text_edit_insert(" one", 100));
    host.editor_state_mut().mark_saved_revision();
    assert!(!host.editor_state().is_dirty(), "clean right after save");
    assert!(host.editor_state_mut().text_edit_insert(" two", 200));
    assert_eq!(
        host.editor_state().ui.text_editing.as_ref(),
        Some(&node_id),
        "session still open across the mid-burst save"
    );

    let mut path = Some(PathBuf::from("/tmp/current.op"));
    let mut prompted = false;
    let ok = confirm_replace_with(&mut host, &mut path, None, |_, _| {
        prompted = true;
        Some(Choice::Cancel)
    });
    assert!(!ok, "Cancel aborts replacement");
    assert!(
        prompted,
        "coalesced keystrokes after a save must still prompt before replace"
    );
    assert!(
        host.editor_state().is_dirty(),
        "uncommitted edit stays dirty"
    );
    let node = op_editor_core::walkers::find_node(host.editor_state().active_children(), &node_id)
        .expect("text node present");
    let canonical = serde_json::to_value(node).expect("serialize node");
    assert_eq!(
        canonical.get("content").and_then(|v| v.as_str()),
        Some("Hello one two")
    );
}

#[test]
fn open_recent_captures_path_before_save_drain_reorders_recents() {
    use op_host_services::doc_io::{save_to_path, ActionOutcome};

    let path_a = temp_op_path("recent-reorder-a");
    let path_b = temp_op_path("recent-reorder-b");

    let mut state_a = clean_fixture_state();
    state_a.doc.name = Some("DocA".into());
    save_to_path(&state_a, &path_a).expect("save A");

    let mut state_b = clean_fixture_state();
    state_b.doc.name = Some("DocB".into());
    save_to_path(&state_b, &path_b).expect("save B");

    let mut app = crate::DesktopApp::new(None);
    assert!(app.host.replace_editor_state(clean_fixture_state()));
    {
        let ui = &mut app.host.editor_state_mut().editor_ui;
        ui.recent_files.clear();
        // Recents end up [A, B] so index 0 is A before the drain.
        ui.touch_recent_file(path_b.to_string_lossy().into_owned(), 10);
        ui.touch_recent_file(path_a.to_string_lossy().into_owned(), 20);
    }
    assert_eq!(
        app.host.editor_state().editor_ui.recent_files[0].path,
        path_a.to_string_lossy()
    );
    app.host.editor_state_mut().mark_saved_revision();

    // An in-flight background Save As to B completes during the Open
    // Recent drain; its ack calls `touch_recent(B)`, moving B to index 0.
    assert_eq!(
        app.save_session.enqueue(
            app.host.editor_state(),
            app.host.document_epoch(),
            path_b.clone(),
            false,
            None,
        ),
        EnqueueOutcome::Started
    );
    assert!(app.save_session.is_active());

    let outcome = app.run_file_action(op_editor_core::editor_ui_state::FileAction::OpenRecent(0));

    assert_eq!(outcome, ActionOutcome::Saved);
    assert!(!app.save_session.is_active(), "background save was drained");
    assert_eq!(
        app.current_path
            .as_deref()
            .and_then(|p| p.canonicalize().ok()),
        path_a.canonicalize().ok(),
        "must open A (captured before drain), not B (reordered to index 0)"
    );
    assert_eq!(
        app.host.editor_state().doc.name.as_deref(),
        Some("DocA"),
        "loaded document is DocA"
    );

    let _ = std::fs::remove_file(&path_a);
    let _ = std::fs::remove_file(&path_b);
}

fn dirty_app_with_op_path(tag: &str) -> (crate::DesktopApp, PathBuf) {
    let current = temp_op_path(tag);
    let mut app = crate::DesktopApp::new(None);
    app.current_path = Some(current.clone());
    app.host.editor_state_mut().doc.name = Some("dirty-import-target".into());
    app.host.editor_state_mut().mark_document_changed();
    assert!(app.document_is_dirty());
    (app, current)
}

fn unique_import_path(stem: &str, extension: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "op-{stem}-{}-{nanos}.{extension}",
        std::process::id()
    ))
}

#[test]
fn dirty_production_figma_import_dont_save_spawns_after_poll() {
    let (mut app, current) = dirty_app_with_op_path("fig-dont-save");
    // Unique stem with no adjacent `.op` so the overwrite prompt is skipped.
    let fig_path = unique_import_path("dirty-fig-dont-save", "fig");
    app.file_dialogs.set_test_choice(Some(Choice::No));
    assert!(
        !app.begin_figma_import(fig_path.clone()),
        "dirty production import waits for the unsaved-changes prompt"
    );
    assert!(app.file_dialogs.is_pending());
    assert!(app.current_figma_import.is_none());
    assert_eq!(app.current_path.as_deref(), Some(current.as_path()));

    app.poll_file_dialog();

    assert!(
        app.current_figma_import.is_some(),
        "Don't Save must spawn the already-approved Figma import"
    );
    assert_eq!(
        app.current_path.as_deref(),
        Some(current.as_path()),
        "current .op path stays until the worker finishes"
    );
    crate::figma_import_session::cancel(&mut app.host, &mut app.current_figma_import);
}

#[test]
fn dirty_production_figma_import_cancel_keeps_dirty_document() {
    let (mut app, current) = dirty_app_with_op_path("fig-cancel");
    let revision = app.host.editor_state().revision;
    let fig_path = unique_import_path("dirty-fig-cancel", "fig");
    app.file_dialogs.set_test_choice(Some(Choice::Cancel));
    assert!(!app.begin_figma_import(fig_path));
    app.poll_file_dialog();

    assert!(app.current_figma_import.is_none(), "Cancel must not spawn");
    assert!(
        app.host.editor_state().is_dirty(),
        "dirty document preserved"
    );
    assert_eq!(app.host.editor_state().revision, revision);
    assert_eq!(app.current_path.as_deref(), Some(current.as_path()));
    assert!(app.file_dialogs.pending_figma_path.is_none());
    assert!(app.file_dialogs.pending_figma_output.is_none());
}

#[test]
fn dirty_production_html_import_dont_save_spawns_after_poll() {
    let (mut app, current) = dirty_app_with_op_path("html-dont-save");
    let html_path = unique_import_path("dirty-html-dont-save", "html");
    app.file_dialogs.set_test_choice(Some(Choice::No));
    assert!(
        !app.begin_html_import(html_path),
        "dirty production HTML import waits for the unsaved-changes prompt"
    );
    assert!(app.file_dialogs.is_pending());
    assert!(app.current_html_import.is_none());
    assert_eq!(app.current_path.as_deref(), Some(current.as_path()));

    app.poll_file_dialog();

    assert!(
        app.current_html_import.is_some(),
        "Don't Save must spawn the HTML import"
    );
    assert_eq!(app.current_path.as_deref(), Some(current.as_path()));
    crate::html_import_session::cancel(&mut app.host, &mut app.current_html_import);
}

#[test]
fn dirty_production_html_import_cancel_keeps_dirty_document() {
    let (mut app, current) = dirty_app_with_op_path("html-cancel");
    let revision = app.host.editor_state().revision;
    let html_path = unique_import_path("dirty-html-cancel", "html");
    app.file_dialogs.set_test_choice(Some(Choice::Cancel));
    assert!(!app.begin_html_import(html_path));
    app.poll_file_dialog();

    assert!(app.current_html_import.is_none(), "Cancel must not spawn");
    assert!(
        app.host.editor_state().is_dirty(),
        "dirty document preserved"
    );
    assert_eq!(app.host.editor_state().revision, revision);
    assert_eq!(app.current_path.as_deref(), Some(current.as_path()));
    assert!(app.file_dialogs.pending_html_path.is_none());
}
