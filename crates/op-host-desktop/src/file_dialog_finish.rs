//! Apply a completed native file dialog. Stage D finishes every remaining
//! picker after Open, HTML import, Figma import, and document Save As.

#[path = "file_dialog_finish_message.rs"]
mod file_dialog_finish_message;
#[path = "file_dialog_finish_poll.rs"]
mod file_dialog_finish_poll;
#[path = "file_dialog_start.rs"]
mod file_dialog_start;

use crate::file_dialog::{DialogKind, DialogPurpose, DialogRequest, DialogResult, SaveAsAfter};
#[cfg(test)]
use crate::message_dialog::Choice;
use crate::persistence;
use crate::persistence_replace_guard::ReplaceFollowUp;
use winit::event_loop::ActiveEventLoop;

impl crate::DesktopApp {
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
            DialogPurpose::ExportImage { snapshot } => {
                persistence::finish_export_image(&mut self.host, &snapshot, result);
            }
            DialogPurpose::ExportGlb => persistence::finish_export_glb(&mut self.host, result),
            DialogPurpose::ExportMotion { request } => {
                persistence::finish_export_motion(&mut self.host, request, result);
            }
            DialogPurpose::ExportDeckPdfSelection { boards } => {
                persistence::finish_export_deck_pdf(&mut self.host, &boards, result);
            }
            DialogPurpose::ExportAllFrames { plan, page, scale } => {
                crate::persistence_export_batch::finish_export_all_frames(
                    &mut self.host,
                    &plan,
                    &page,
                    scale,
                    result,
                );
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
            DialogPurpose::PickFillImage { page, node } => {
                crate::persistence_image::finish_pick_fill_image(
                    &mut self.host,
                    &page,
                    &node,
                    result,
                );
            }
            DialogPurpose::RelinkImage { page, node } => {
                crate::persistence_image::finish_relink_image(&mut self.host, &page, &node, result);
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
        if self.file_dialogs.is_pending() {
            return false;
        }
        self.capture_prompt_revision();
        self.bind_dialog_context();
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
            self.file_dialogs.pending_legacy_open = None;
            self.file_dialogs.pending_legacy_choice = None;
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
                if self.file_dialogs.is_pending() {
                    // An alert (or another prompt) still owns the host. Keep
                    // the close follow-up until the host is idle.
                    self.pending_save_as_after = Some(after);
                    return;
                }
                self.host.commit_pending_input_pub();
                if self.document_is_dirty() {
                    self.pending_close_after_save = false;
                    let _ = self.confirm_close();
                } else {
                    // Authorize through the same identity/revision snapshot as
                    // a named close so a later draft or edit cannot exit.
                    self.pending_close_after_save = false;
                    self.authorize_exit_after_close();
                }
            }
            SaveAsAfter::OpenDocument => {
                self.host.commit_pending_input_pub();
                if self.document_is_dirty() {
                    if self.file_dialogs.is_pending() {
                        // Keep the replace follow-up until the host is idle so
                        // a queued alert cannot drop the second prompt.
                        self.pending_save_as_after = Some(after);
                        return;
                    }
                    if let Some(follow_up) = self.pending_replace_after_save.take() {
                        if crate::persistence_replace_guard::confirm_replace_for_app(
                            self,
                            follow_up.clone(),
                        ) {
                            self.apply_replace_follow_up(follow_up);
                        } else if !self.file_dialogs.is_pending() {
                            if matches!(follow_up, ReplaceFollowUp::FigmaImport(_)) {
                                self.file_dialogs.pending_figma_path = None;
                                self.file_dialogs.pending_figma_output = None;
                            }
                            if matches!(follow_up, ReplaceFollowUp::HtmlImport(_)) {
                                self.file_dialogs.pending_html_path = None;
                            }
                        }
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
        let close_exit_pending =
            self.file_dialogs.exit_after_close_prompt || self.pending_close_after_save;
        if close_exit_pending && self.save_session.is_active() && !self.finish_background_saves() {
            self.cancel_exit_after_close();
            return false;
        }
        if close_exit_pending && self.save_session.is_active() {
            return false;
        }
        if self.take_exit_after_close_prompt() || self.take_exit_after_alert() {
            true
        } else if self.pending_close_after_save
            && self.pending_save_as_after.is_none()
            && !self.file_dialogs.is_pending()
            && self.current_path.is_some()
        {
            self.host.commit_pending_input_pub();
            if self.document_is_dirty() {
                self.pending_close_after_save = false;
                let _ = self.confirm_close();
                false
            } else {
                self.pending_close_after_save = false;
                true
            }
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
#[path = "file_dialog_finish_tests.rs"]
mod tests;
