//! Apply a completed native file dialog. Stage D finishes every remaining
//! picker after Open, HTML import, Figma import, and document Save As.

#[path = "file_dialog_finish_message.rs"]
mod file_dialog_finish_message;
#[path = "file_dialog_start.rs"]
mod file_dialog_start;

use crate::file_dialog::{DialogKind, DialogPurpose, DialogRequest, DialogResult, SaveAsAfter};
#[cfg(test)]
use crate::message_dialog::Choice;
use crate::persistence;
use crate::persistence_replace_guard::ReplaceFollowUp;
use winit::event_loop::ActiveEventLoop;

impl crate::DesktopApp {
    pub(crate) fn poll_file_dialog(&mut self) {
        self.bind_dialog_context();
        let Some((purpose, result)) = self.file_dialogs.poll() else {
            return;
        };
        let completed_identity = self
            .file_dialogs
            .completed_identity()
            .unwrap_or_else(|| self.live_document_identity());
        if purpose.document_bound() && completed_identity != self.live_document_identity() {
            if let DialogPurpose::SaveAs { after } = purpose {
                // Identity changed: clear Save As follow-up, but do not
                // restore merge UI onto the replacement document.
                self.clear_save_as_follow_up_for_identity(after, false);
            }
            self.show_queued_alert_if_idle();
            return;
        }
        if purpose.mutates_document() {
            let edit = self.collab_runtime.open_background_edit(&mut self.host);
            if edit == op_collab_host::BackgroundEdit::Busy {
                self.file_dialogs
                    .restore_completed(purpose, result, completed_identity);
                return;
            }
            self.apply_dialog_completion(purpose, result);
            if !self
                .collab_runtime
                .close_background_edit(edit, &mut self.host)
            {
                self.redraw_dirty = true;
            }
        } else {
            self.apply_dialog_completion(purpose, result);
        }
        self.show_queued_alert_if_idle();
        self.request_redraw(true);
    }

    fn show_queued_alert_if_idle(&mut self) {
        if self.file_dialogs.is_pending() {
            return;
        }
        let Some(alert) = self.file_dialogs.take_queued_alert() else {
            return;
        };
        self.bind_dialog_context();
        crate::message_dialog::alert(&alert.title, &alert.body, alert.level);
    }

    fn apply_dialog_completion(&mut self, purpose: DialogPurpose, result: DialogResult) {
        match purpose {
            DialogPurpose::ConfirmClose
            | DialogPurpose::ConfirmReplace { .. }
            | DialogPurpose::ConfirmReload { .. }
            | DialogPurpose::FigmaOverwrite { .. }
            | DialogPurpose::LegacyUpgrade
            | DialogPurpose::UpdateAvailable { .. }
            | DialogPurpose::Alert => self.finish_message_purpose(purpose, result),
            DialogPurpose::OpenDocument => self.finish_open_document(result),
            DialogPurpose::ImportHtml => self.finish_import_html(result),
            DialogPurpose::ImportFigma => self.finish_import_figma(result),
            DialogPurpose::SaveAs { after } => self.finish_save_as(after, result),
            DialogPurpose::ExportImage => persistence::finish_export_image(&mut self.host, result),
            DialogPurpose::ExportGlb => persistence::finish_export_glb(&mut self.host, result),
            DialogPurpose::ExportMotion { request } => {
                persistence::finish_export_motion(&mut self.host, request, result);
            }
            DialogPurpose::ExportDeckPdfSelection => {
                persistence::finish_export_deck_pdf(&mut self.host, result);
            }
            DialogPurpose::ExportAllFrames => {
                crate::persistence_export_batch::finish_export_all_frames(&mut self.host, result);
            }
            DialogPurpose::ExportSlideshowHtml => {
                crate::persistence_export_html::finish_export_slideshow_html(
                    &mut self.host,
                    result,
                );
            }
            DialogPurpose::ExportPptx => {
                crate::persistence_export_pptx::finish_export_pptx(&mut self.host, result);
            }
            DialogPurpose::Share => {
                crate::persistence_share::finish_share(
                    &mut self.host,
                    self.current_path.as_deref(),
                    result,
                );
            }
            DialogPurpose::ImportImageOrSvg => {
                crate::persistence_image::finish_import_image_or_svg(&mut self.host, result);
            }
            DialogPurpose::PickFillImage => {
                crate::persistence_image::finish_pick_fill_image(&mut self.host, result);
            }
            DialogPurpose::RelinkImage => {
                crate::persistence_image::finish_relink_image(&mut self.host, result);
            }
            DialogPurpose::ImportFont => {
                crate::font_import_host::finish_import_font(&mut self.host, result);
                self.host.refresh_missing_fonts_prompt();
            }
            DialogPurpose::ImportMissingFont { row } => {
                crate::font_import_host::finish_import_missing_font(&mut self.host, row, result);
                self.host.refresh_missing_fonts_prompt();
            }
            DialogPurpose::ImportStyle => {
                crate::style_import_host::finish_style_import(self, result);
            }
            DialogPurpose::ImportDesignMd => self.finish_import_design_md(result),
            DialogPurpose::ExportDesignMd => self.finish_export_design_md(result),
            DialogPurpose::ImportKit => self.finish_import_kit(result),
            DialogPurpose::ExportKit => self.finish_export_kit(result),
            DialogPurpose::ImportThemePreset => {
                crate::theme_preset_host::finish_import_preset(&mut self.host, result);
            }
            DialogPurpose::ExportThemePreset => {
                crate::theme_preset_host::finish_export_preset(self.host.editor_state(), result);
            }
            DialogPurpose::ImportSshKey => self.finish_import_ssh_key(result),
            DialogPurpose::OpenGitRepo => self.finish_open_git_repo(result),
            DialogPurpose::PickCloneDest => self.finish_pick_clone_dest(result),
            DialogPurpose::ImportCadDxf => crate::cad_files::finish_import(self, result),
            DialogPurpose::ExportCad { action_debug } => {
                crate::cad_files::finish_export(self, &action_debug, result);
            }
            DialogPurpose::ImportVideo { request } => {
                self.finish_import_video(request, result);
            }
            DialogPurpose::ImportAudio { request } => {
                crate::voiceover_host::finish_import_audio(self, request, result);
            }
            DialogPurpose::ChatAttachments => {
                crate::chat_attachment::finish_attachment_pick(&mut self.host, result);
            }
            DialogPurpose::ExportCodegen { bytes } => {
                crate::codegen_export::finish_export_codegen(&self.host, bytes, result);
            }
        }
    }

    pub(crate) fn start_open_document_dialog(&mut self) -> bool {
        self.bind_dialog_context();
        if self.file_dialogs.is_pending() {
            return false;
        }
        self.capture_prompt_revision();
        self.start_pick_file_dialog(
            DialogPurpose::OpenDocument,
            vec![(
                op_editor_ui::PRODUCT_NAME.to_string(),
                persistence::DOCUMENT_EXTENSIONS
                    .iter()
                    .map(|ext| (*ext).to_string())
                    .collect(),
            )],
        )
    }

    pub(crate) fn start_import_html_dialog(&mut self) -> bool {
        self.start_pick_file_dialog(
            DialogPurpose::ImportHtml,
            vec![(
                "HTML / ZIP".to_string(),
                vec!["html".to_string(), "htm".to_string(), "zip".to_string()],
            )],
        )
    }

    pub(crate) fn start_import_figma_dialog(&mut self) -> bool {
        self.start_pick_file_dialog(
            DialogPurpose::ImportFigma,
            vec![("Figma".to_string(), vec!["fig".to_string()])],
        )
    }

    pub(crate) fn start_save_as(&mut self, after: SaveAsAfter) -> bool {
        if !self.host.gate_collaboration_action(
            op_editor_core::CollabGateAction::SaveFork,
            op_editor_core::CollabEditSource::User,
        ) {
            return false;
        }
        self.bind_dialog_context();
        let state = self.host.editor_state();
        let title =
            op_i18n::translate(state.editor_ui.locale, "dialog.pickerSaveTitle").to_string();
        let file_name = format!(
            "{}.op",
            op_editor_core::export_name::document_export_stem(state)
        );
        let started = self.file_dialogs.start(
            self.window.as_ref(),
            DialogRequest {
                kind: DialogKind::SaveFile,
                title: Some(title),
                filters: vec![(
                    op_editor_ui::PRODUCT_NAME.to_string(),
                    persistence::DOCUMENT_EXTENSIONS
                        .iter()
                        .map(|ext| (*ext).to_string())
                        .collect(),
                )],
                file_name: Some(file_name),
            },
            DialogPurpose::SaveAs { after },
        );
        if started {
            self.pending_save_as_after = Some(after);
            self.file_dialogs.save_as_identity = Some(self.live_document_identity());
            if after == SaveAsAfter::CloseWindow {
                self.pending_close_after_save = true;
            }
        }
        started
    }

    fn start_pick_file_dialog(
        &mut self,
        purpose: DialogPurpose,
        filters: Vec<(String, Vec<String>)>,
    ) -> bool {
        let title = op_i18n::translate(
            self.host.editor_state().editor_ui.locale,
            "dialog.pickerOpenTitle",
        )
        .to_string();
        self.file_dialogs.start(
            self.window.as_ref(),
            DialogRequest {
                kind: DialogKind::PickFile,
                title: Some(title),
                filters,
                file_name: None,
            },
            purpose,
        )
    }

    fn finish_open_document(&mut self, result: DialogResult) {
        let DialogResult::Path(path) = result else {
            return;
        };
        self.host.commit_pending_input_pub();
        if self.prompt_has_newer_edits()
            && !crate::persistence_replace_guard::confirm_replace_for_app(
                self,
                ReplaceFollowUp::ExternalPath(path.clone()),
            )
        {
            return;
        }
        if persistence::handle_open(
            &mut self.host,
            &mut self.current_path,
            self.window.as_ref(),
            path,
        ) {
            self.mark_document_saved();
        }
        self.request_redraw(true);
    }

    fn finish_import_html(&mut self, result: DialogResult) {
        let DialogResult::Path(path) = result else {
            return;
        };
        let _ = self.begin_html_import(path);
    }

    fn finish_import_figma(&mut self, result: DialogResult) {
        let DialogResult::Path(path) = result else {
            return;
        };
        let _ = self.begin_figma_import(path);
    }

    fn finish_save_as(&mut self, after: SaveAsAfter, result: DialogResult) {
        match result {
            DialogResult::Cancelled
            | DialogResult::Paths(_)
            | DialogResult::Message(_)
            | DialogResult::AlertDone { .. } => {
                self.clear_save_as_follow_up(after);
            }
            DialogResult::Path(path) => {
                if !self.enqueue_save_as_path(path) {
                    self.clear_save_as_follow_up(after);
                    return;
                }
                if !self.save_session.is_active() {
                    self.continue_after_save_as_write(true);
                }
            }
        }
    }

    fn clear_save_as_follow_up(&mut self, after: SaveAsAfter) {
        self.clear_save_as_follow_up_for_identity(after, true);
    }

    fn clear_save_as_follow_up_for_identity(&mut self, after: SaveAsAfter, restore_merge: bool) {
        if after == SaveAsAfter::CloseWindow {
            self.pending_close_after_save = false;
        }
        if self.pending_save_as_after == Some(after) {
            self.pending_save_as_after = None;
        }
        if after == SaveAsAfter::OpenDocument {
            self.pending_replace_after_save = None;
            self.file_dialogs.pending_figma_path = None;
            self.file_dialogs.pending_figma_output = None;
            self.file_dialogs.pending_html_path = None;
        }
        if after == SaveAsAfter::ReloadGit {
            self.pending_git_reload_follow_up = None;
            if restore_merge {
                self.restore_pending_merge_resolve();
            } else {
                self.file_dialogs.pending_merge_resolve = None;
            }
        }
        self.file_dialogs.save_as_identity = None;
    }

    pub(crate) fn continue_after_save_as_write(&mut self, save_ok: bool) {
        let Some(after) = self.pending_save_as_after.take() else {
            return;
        };
        if !save_ok {
            self.clear_save_as_follow_up(after);
            self.pending_save_as_after = None;
            return;
        }
        if self
            .file_dialogs
            .save_as_identity
            .is_some_and(|identity| identity != self.live_document_identity())
        {
            self.clear_save_as_follow_up(after);
            return;
        }
        self.file_dialogs.save_as_identity = None;
        match after {
            SaveAsAfter::Stay => {}
            SaveAsAfter::CloseWindow => {
                self.host.commit_pending_input_pub();
                if self.document_is_dirty() {
                    self.pending_close_after_save = false;
                    let _ = self.confirm_close();
                }
                // Otherwise leave `pending_close_after_save` set so the event
                // loop can exit the same way `on_close_requested` does.
            }
            SaveAsAfter::OpenDocument => {
                self.host.commit_pending_input_pub();
                if self.document_is_dirty() {
                    if let Some(follow_up) = self.pending_replace_after_save.clone() {
                        let _ = crate::persistence_replace_guard::confirm_replace_for_app(
                            self, follow_up,
                        );
                        return;
                    }
                }
                self.resume_replace_after_save();
            }
            SaveAsAfter::ReloadGit => {
                if let Some(follow_up) = self.pending_git_reload_follow_up.take() {
                    self.resume_git_reload_follow_up(follow_up);
                }
            }
        }
    }

    fn resume_replace_after_save(&mut self) {
        match self.pending_replace_after_save.take() {
            Some(ReplaceFollowUp::OpenDocument) | None => {
                let _ = self.start_open_document_dialog();
            }
            Some(ReplaceFollowUp::New) => {
                if persistence::new_document(
                    &mut self.host,
                    &mut self.current_path,
                    self.window.as_ref(),
                ) == op_host_services::doc_io::ActionOutcome::Saved
                {
                    self.mark_document_saved();
                }
            }
            Some(ReplaceFollowUp::OpenRecent(target)) => {
                if persistence::open_recent_path(
                    &mut self.host,
                    &mut self.current_path,
                    self.window.as_ref(),
                    &target,
                ) == op_host_services::doc_io::ActionOutcome::Saved
                {
                    self.mark_document_saved();
                }
            }
            Some(ReplaceFollowUp::ExternalPath(path)) => {
                if persistence::open_path(
                    &mut self.host,
                    path,
                    &mut self.current_path,
                    self.window.as_ref(),
                ) {
                    self.mark_document_saved();
                }
            }
            Some(ReplaceFollowUp::FigmaImport(path)) => {
                self.spawn_approved_figma_import(path);
            }
            Some(ReplaceFollowUp::HtmlImport(path)) => {
                self.spawn_approved_html_import(path);
            }
            Some(ReplaceFollowUp::LegacyUpgrade) => {
                self.apply_replace_follow_up(ReplaceFollowUp::LegacyUpgrade);
            }
        }
        self.request_redraw(true);
    }

    pub(crate) fn take_exit_after_close_save(&mut self) -> bool {
        if self.take_exit_after_close_prompt() || self.take_exit_after_alert() {
            true
        } else if self.pending_close_after_save
            && self.pending_save_as_after.is_none()
            && !self.file_dialogs.is_pending()
            && !self.save_session.is_active()
            && self.current_path.is_some()
            && !self.document_is_dirty()
        {
            self.pending_close_after_save = false;
            true
        } else {
            false
        }
    }

    pub(crate) fn exit_after_close(&mut self, event_loop: &ActiveEventLoop) {
        self.host.flush_settings_input();
        op_host_services::settings_io::save(self.host.editor_state());
        event_loop.exit();
    }

    #[cfg(test)]
    pub(crate) fn confirm_document_reload_with(
        &mut self,
        follow_up: crate::git_host::GitReloadFollowUp,
        ask: impl FnOnce(&str, &str, crate::message_dialog::ThreeButtons<'_>) -> Option<Choice>,
    ) -> bool {
        self.host.commit_pending_input_pub();
        if self.save_session.is_active() && !self.finish_background_saves() {
            return false;
        }
        if !self.document_is_dirty() {
            return true;
        }
        let locale = self.host.editor_state().editor_ui.locale;
        let choice = ask(
            op_i18n::translate(locale, "git.reload.confirmTitle"),
            op_i18n::translate(locale, "git.reload.confirmBody"),
            crate::message_dialog::ThreeButtons {
                yes: op_i18n::translate(locale, "topbar.save"),
                no: op_i18n::translate(locale, "topbar.dontSave"),
                cancel: op_i18n::translate(locale, "common.cancel"),
            },
        );
        match choice {
            Some(Choice::Yes) | None => {
                self.host.commit_variable_row_focus_if_any_pub();
                if self.current_path.is_some() {
                    self.request_background_save() && self.finish_background_saves()
                } else {
                    self.pending_git_reload_follow_up = Some(follow_up);
                    if !self.start_save_as(SaveAsAfter::ReloadGit) {
                        self.pending_git_reload_follow_up = None;
                    }
                    false
                }
            }
            Some(Choice::No) => true,
            Some(Choice::Cancel) => false,
        }
    }

    #[cfg(test)]
    pub(crate) fn confirm_close_with(
        &mut self,
        ask: impl FnOnce(&str, &str, crate::message_dialog::ThreeButtons<'_>) -> Option<Choice>,
    ) -> bool {
        if self.save_session.is_active() && !self.finish_background_saves() {
            return false;
        }
        if !self.document_is_dirty() {
            return true;
        }
        let locale = self.host.editor_state().editor_ui.locale;
        let name = self
            .current_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| op_i18n::translate(locale, "dialog.untitledDocument").to_string());
        let body = op_i18n::translate(locale, "dialog.closeBody").replace("{{name}}", &name);
        let choice = ask(
            op_i18n::translate(locale, "dialog.unsavedTitle"),
            &body,
            crate::message_dialog::ThreeButtons {
                yes: op_i18n::translate(locale, "topbar.save"),
                no: op_i18n::translate(locale, "topbar.dontSave"),
                cancel: op_i18n::translate(locale, "common.cancel"),
            },
        );
        match choice {
            Some(Choice::Yes) | None => {
                self.host.commit_variable_row_focus_if_any_pub();
                self.save_before_follow_up(SaveAsAfter::CloseWindow)
            }
            Some(Choice::No) => true,
            Some(Choice::Cancel) => false,
        }
    }

    fn save_before_follow_up(&mut self, untitled_after: SaveAsAfter) -> bool {
        if self.current_path.is_some() {
            self.request_background_save() && self.finish_background_saves()
        } else {
            let _ = self.start_save_as(untitled_after);
            false
        }
    }
}

#[cfg(test)]
#[path = "file_dialog_review_tests.rs"]
mod review_tests;

#[cfg(test)]
mod tests {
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
        assert!(app.pending_close_after_save);
        app.poll_file_dialog();
        assert!(
            !app.pending_close_after_save,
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
            app.pending_git_reload_follow_up,
            Some(crate::git_host::GitReloadFollowUp::Pull)
        );
        app.poll_file_dialog();
        assert_eq!(app.pending_git_reload_follow_up, None);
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
        assert_eq!(app.pending_git_reload_follow_up, None);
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
            app.pending_git_reload_follow_up,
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
        assert_eq!(app.pending_git_reload_follow_up, None);
        assert_eq!(app.current_path, None);
        assert!(app.document_is_dirty());
        assert!(!app.file_dialogs.is_pending());
    }
}
