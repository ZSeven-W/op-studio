//! Apply a completed native message dialog. Answers arrive here from
//! `poll_file_dialog` after the shared host lock is released.

use crate::file_dialog::{DialogPurpose, DialogResult, SaveAsAfter};
use crate::message_dialog::Choice;
use crate::persistence;
use crate::persistence_replace_guard::ReplaceFollowUp;

impl crate::DesktopApp {
    pub(crate) fn bind_dialog_context(&mut self) {
        self.file_dialogs
            .set_document_identity(self.live_document_identity());
        crate::message_dialog::bind_dialog_context(
            self.file_dialogs.as_mut(),
            self.window.as_ref(),
        );
    }

    pub(crate) fn live_document_identity(&self) -> crate::file_dialog::DocumentIdentity {
        crate::file_dialog::DocumentIdentity {
            epoch: self.host.document_epoch(),
            generation: self.host.editor_state().document_generation(),
        }
    }

    pub(crate) fn capture_prompt_revision(&mut self) {
        self.file_dialogs.prompt_revision = Some((
            self.live_document_identity(),
            self.host.editor_state().document_revision(),
        ));
    }

    pub(crate) fn prompt_has_newer_edits(&self) -> bool {
        let Some((identity, revision)) = self.file_dialogs.prompt_revision else {
            return false;
        };
        identity != self.live_document_identity()
            || self.host.editor_state().document_revision() != revision
    }

    /// Guard a document-reloading Git action against unsaved in-memory edits.
    pub(crate) fn confirm_document_reload(
        &mut self,
        follow_up: crate::git_host::GitReloadFollowUp,
    ) -> bool {
        // Bind first so a drain-time error alert can start, then write host
        // fields and rebind before `ask_three` reconstructs the host pointer.
        self.bind_dialog_context();
        if self.file_dialogs.reload_preconfirmed {
            return true;
        }
        self.host.commit_pending_input_pub();
        if self.save_session.is_active() && !self.finish_background_saves() {
            return false;
        }
        if !self.document_is_dirty() {
            return true;
        }
        if self.file_dialogs.is_pending() {
            return false;
        }
        self.capture_prompt_revision();
        self.bind_dialog_context();
        let locale = self.host.editor_state().editor_ui.locale;
        let _ = crate::message_dialog::ask_three(
            crate::file_dialog::DialogPurpose::ConfirmReload { follow_up },
            op_i18n::translate(locale, "git.reload.confirmTitle"),
            op_i18n::translate(locale, "git.reload.confirmBody"),
            rfd::MessageLevel::Warning,
            crate::message_dialog::ThreeButtons {
                yes: op_i18n::translate(locale, "topbar.save"),
                no: op_i18n::translate(locale, "topbar.dontSave"),
                cancel: op_i18n::translate(locale, "common.cancel"),
            },
        );
        false
    }

    /// True when the in-flight dialog is this Git reload prompt.
    pub(crate) fn reload_prompt_is_pending(&self) -> bool {
        matches!(
            self.file_dialogs.active_purpose(),
            Some(crate::file_dialog::DialogPurpose::ConfirmReload { .. })
        )
    }

    /// Returns `true` when it is safe to close. Untitled Save starts Save As
    /// and returns `false` so the close path does not exit yet. A dirty
    /// document starts the unsaved-changes prompt and returns `false`.
    pub(crate) fn confirm_close(&mut self) -> bool {
        // Bind first so a drain-time error alert can start, then write host
        // fields and rebind before `ask_three` reconstructs the host pointer.
        self.bind_dialog_context();
        if self.save_session.is_active() && !self.finish_background_saves() {
            return false;
        }
        if !self.document_is_dirty() {
            return true;
        }
        if self.file_dialogs.is_pending() {
            return false;
        }
        self.capture_prompt_revision();
        self.bind_dialog_context();
        let locale = self.host.editor_state().editor_ui.locale;
        let name = self
            .current_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| op_i18n::translate(locale, "dialog.untitledDocument").to_string());
        let body = op_i18n::translate(locale, "dialog.closeBody").replace("{{name}}", &name);
        let _ = crate::message_dialog::ask_three(
            crate::file_dialog::DialogPurpose::ConfirmClose,
            op_i18n::translate(locale, "dialog.unsavedTitle"),
            &body,
            rfd::MessageLevel::Warning,
            crate::message_dialog::ThreeButtons {
                yes: op_i18n::translate(locale, "topbar.save"),
                no: op_i18n::translate(locale, "topbar.dontSave"),
                cancel: op_i18n::translate(locale, "common.cancel"),
            },
        );
        false
    }

    pub(crate) fn begin_figma_import_async(&mut self, path: std::path::PathBuf) -> bool {
        if !self.host.gate_collaboration_action(
            op_editor_core::CollabGateAction::ReplaceDocument,
            op_editor_core::CollabEditSource::Import,
        ) {
            return false;
        }
        if self
            .current_figma_import
            .as_ref()
            .is_some_and(|session| session.path() == path.as_path())
        {
            return true;
        }
        if self.figma_import_is_busy() {
            return false;
        }
        match crate::figma_import_session::adjacent_output_needs_prompt(&path) {
            Ok(false) => {
                self.file_dialogs.pending_figma_output =
                    Some(crate::figma_import_session::ImportOutputMode::CreateFixed);
                self.continue_figma_import_after_output_mode(path);
                self.current_figma_import.is_some()
            }
            Ok(true) => {
                self.file_dialogs.pending_figma_path = Some(path.clone());
                self.bind_dialog_context();
                let locale = self.host.editor_state().editor_ui.locale;
                let output_path = crate::figma_import_session::adjacent_op_path_for_prompt(&path)
                    .unwrap_or_else(|_| path.clone());
                let name = output_path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| output_path.display().to_string());
                let body =
                    op_i18n::translate(locale, "figma.overwriteBody").replace("{{name}}", &name);
                if !crate::message_dialog::ask_three(
                    crate::file_dialog::DialogPurpose::FigmaOverwrite { path },
                    op_i18n::translate(locale, "figma.overwriteTitle"),
                    &body,
                    rfd::MessageLevel::Warning,
                    crate::message_dialog::ThreeButtons {
                        yes: op_i18n::translate(locale, "dialog.replace"),
                        no: op_i18n::translate(locale, "dialog.keepBoth"),
                        cancel: op_i18n::translate(locale, "common.cancel"),
                    },
                ) {
                    self.file_dialogs.pending_figma_path = None;
                    self.file_dialogs.pending_figma_output = None;
                }
                false
            }
            Err(error) => {
                self.bind_dialog_context();
                crate::persistence::show_error_dialog_public(
                    &self.host,
                    op_host_services::doc_io::ErrorKind::Save,
                    Some(&path),
                    &error.to_string(),
                );
                false
            }
        }
    }

    pub(crate) fn open_document_path(&mut self, path: std::path::PathBuf) -> bool {
        self.bind_dialog_context();
        crate::persistence::open_path(
            &mut self.host,
            path,
            &mut self.current_path,
            self.window.as_ref(),
        )
    }

    pub(super) fn finish_message_purpose(&mut self, purpose: DialogPurpose, result: DialogResult) {
        match purpose {
            DialogPurpose::ConfirmClose => self.finish_confirm_close(message_choice(result)),
            DialogPurpose::ConfirmReplace { follow_up } => {
                self.finish_confirm_replace(follow_up, message_choice(result));
            }
            DialogPurpose::ConfirmReload { follow_up } => {
                self.finish_confirm_reload(follow_up, message_choice(result));
            }
            DialogPurpose::FigmaOverwrite { path } => {
                self.finish_figma_overwrite(path, message_choice(result));
            }
            DialogPurpose::LegacyUpgrade => self.finish_legacy_upgrade(message_choice(result)),
            DialogPurpose::UpdateAvailable { version } => {
                if message_choice(result) == Some(Choice::Yes) {
                    crate::update_check::download_and_open_installer(&version);
                }
            }
            DialogPurpose::Alert => self.finish_alert(result),
            _ => {}
        }
    }

    fn finish_alert(&mut self, result: DialogResult) {
        let displayed = matches!(result, DialogResult::AlertDone { displayed: true });
        if let Some((title, body)) = self.file_dialogs.pending_alert_text.take() {
            if !displayed {
                crate::message_dialog::message_dialog_async::stderr_alert(&title, &body);
            }
        }
        // Leave `exit_after_alert` set. `poll_file_dialog` runs this before
        // `take_exit_after_alert()`, which is the only consumer that may
        // clear the flag and exit after a fatal GPU-init alert.
    }

    fn finish_confirm_close(&mut self, choice: Option<Choice>) {
        self.host.commit_pending_input_pub();
        match choice {
            Some(Choice::Yes) | None => {
                if self.save_before_follow_up(SaveAsAfter::CloseWindow) {
                    self.authorize_exit_after_close();
                }
            }
            Some(Choice::No) => {
                if self.prompt_has_newer_edits() && !self.confirm_close() {
                    return;
                }
                if self.save_session.is_active() && !self.finish_background_saves() {
                    return;
                }
                self.authorize_exit_after_close();
            }
            Some(Choice::Cancel) => {}
        }
    }

    fn finish_confirm_replace(&mut self, follow_up: ReplaceFollowUp, choice: Option<Choice>) {
        self.host.commit_pending_input_pub();
        match choice {
            Some(Choice::Yes) | None => {
                if !crate::persistence_replace_guard::drain_before_replace_for_app(self) {
                    self.clear_pending_import_replace();
                    return;
                }
                if self.current_path.is_some() {
                    if matches!(
                        persistence::handle_save(
                            &mut self.host,
                            &mut self.current_path,
                            self.window.as_ref(),
                        ),
                        persistence::SaveActionOutcome::Saved
                    ) {
                        self.apply_replace_follow_up(follow_up);
                    } else {
                        self.clear_pending_import_replace();
                    }
                } else {
                    self.file_dialogs.pending_replace_after_save = Some(follow_up);
                    if !self.start_save_as(SaveAsAfter::OpenDocument) {
                        self.file_dialogs.pending_replace_after_save = None;
                        self.clear_pending_import_replace();
                    }
                }
            }
            Some(Choice::No) => {
                if self.prompt_has_newer_edits()
                    && !crate::persistence_replace_guard::confirm_replace_for_app(
                        self,
                        follow_up.clone(),
                    )
                {
                    return;
                }
                if !crate::persistence_replace_guard::drain_before_replace_for_app(self) {
                    self.clear_pending_import_replace();
                    return;
                }
                self.apply_replace_follow_up(follow_up);
            }
            Some(Choice::Cancel) => self.clear_pending_import_replace(),
        }
    }

    fn figma_import_is_busy(&self) -> bool {
        // `pending_save_as_after` while Figma is parked is already covered by
        // the pending path/output slots kept for that Save As continuation.
        self.file_dialogs.is_pending()
            || self.file_dialogs.pending_figma_path.is_some()
            || self.file_dialogs.pending_figma_output.is_some()
            || matches!(
                self.file_dialogs.pending_replace_after_save,
                Some(ReplaceFollowUp::FigmaImport(_))
            )
    }

    fn clear_pending_import_replace(&mut self) {
        self.file_dialogs.pending_figma_path = None;
        self.file_dialogs.pending_figma_output = None;
        self.file_dialogs.pending_html_path = None;
        self.file_dialogs.pending_legacy_open = None;
        self.file_dialogs.pending_legacy_choice = None;
    }

    fn finish_confirm_reload(
        &mut self,
        follow_up: crate::git_host::GitReloadFollowUp,
        choice: Option<Choice>,
    ) {
        self.host.commit_pending_input_pub();
        match choice {
            Some(Choice::Yes) | None => {
                if self.current_path.is_some() {
                    if self.request_background_save() && self.finish_background_saves() {
                        self.resume_confirmed_git_reload(follow_up);
                    } else if matches!(
                        follow_up,
                        crate::git_host::GitReloadFollowUp::ApplyMergeResolution
                    ) {
                        self.restore_pending_merge_resolve();
                    }
                } else {
                    self.file_dialogs.pending_git_reload_follow_up = Some(follow_up);
                    if !self.start_save_as(SaveAsAfter::ReloadGit) {
                        self.file_dialogs.pending_git_reload_follow_up = None;
                        self.restore_pending_merge_resolve();
                    }
                }
            }
            Some(Choice::No) => {
                if self.prompt_has_newer_edits() && !self.confirm_document_reload(follow_up.clone())
                {
                    return;
                }
                if self.save_session.is_active() && !self.finish_background_saves() {
                    if matches!(
                        follow_up,
                        crate::git_host::GitReloadFollowUp::ApplyMergeResolution
                    ) {
                        self.restore_pending_merge_resolve();
                    }
                    return;
                }
                self.resume_confirmed_git_reload(follow_up);
            }
            Some(Choice::Cancel) => self.restore_pending_merge_resolve(),
        }
    }

    fn resume_confirmed_git_reload(&mut self, follow_up: crate::git_host::GitReloadFollowUp) {
        self.file_dialogs.reload_preconfirmed = true;
        self.resume_git_reload_follow_up(follow_up);
        self.file_dialogs.reload_preconfirmed = false;
    }

    pub(crate) fn restore_pending_merge_resolve(&mut self) {
        if let Some(state) = self.file_dialogs.pending_merge_resolve.take() {
            self.host
                .editor_state_mut()
                .editor_ui
                .git_panel
                .merge_resolve = Some(state);
        }
    }

    pub(crate) fn apply_replace_follow_up(&mut self, follow_up: ReplaceFollowUp) {
        match follow_up {
            ReplaceFollowUp::OpenDocument => {
                let _ = self.start_open_document_dialog();
            }
            ReplaceFollowUp::New => {
                if persistence::new_document(
                    &mut self.host,
                    &mut self.current_path,
                    self.window.as_ref(),
                ) == op_host_services::doc_io::ActionOutcome::Saved
                {
                    self.mark_document_saved();
                }
            }
            ReplaceFollowUp::OpenRecent(target) => {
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
            ReplaceFollowUp::ExternalPath(path) => {
                if self.open_document_path(path) {
                    self.mark_document_saved();
                }
            }
            ReplaceFollowUp::FigmaImport(path) => {
                self.spawn_approved_figma_import(path);
            }
            ReplaceFollowUp::HtmlImport(path) => {
                self.spawn_approved_html_import(path);
            }
            ReplaceFollowUp::LegacyUpgrade => {
                self.resume_legacy_upgrade_install();
            }
        }
        self.request_redraw(true);
    }

    fn finish_figma_overwrite(&mut self, path: std::path::PathBuf, choice: Option<Choice>) {
        let output_mode = match choice {
            Some(Choice::Yes) => {
                let output_path =
                    match crate::figma_import_session::adjacent_op_path_for_prompt(&path) {
                        Ok(output_path) => output_path,
                        Err(error) => {
                            crate::persistence::show_error_dialog_public(
                                &self.host,
                                op_host_services::doc_io::ErrorKind::Save,
                                Some(&path),
                                &error.to_string(),
                            );
                            self.file_dialogs.pending_figma_path = None;
                            self.file_dialogs.pending_figma_output = None;
                            return;
                        }
                    };
                let expected = match crate::figma_import_session::capture_output_state(&output_path)
                {
                    Ok(expected) => expected,
                    Err(error) => {
                        crate::persistence::show_error_dialog_public(
                            &self.host,
                            op_host_services::doc_io::ErrorKind::Save,
                            Some(&path),
                            &error.to_string(),
                        );
                        self.file_dialogs.pending_figma_path = None;
                        self.file_dialogs.pending_figma_output = None;
                        return;
                    }
                };
                crate::figma_import_session::ImportOutputMode::ReplaceFixed { expected }
            }
            Some(Choice::No) | None => crate::figma_import_session::ImportOutputMode::NumberedCopy,
            Some(Choice::Cancel) => {
                self.file_dialogs.pending_figma_path = None;
                return;
            }
        };
        self.file_dialogs.pending_figma_output = Some(output_mode);
        self.continue_figma_import_after_output_mode(path);
    }

    pub(crate) fn continue_figma_import_after_output_mode(&mut self, path: std::path::PathBuf) {
        self.bind_dialog_context();
        if !crate::persistence_replace_guard::drain_before_replace_for_app(self) {
            self.clear_pending_import_replace();
            return;
        }
        if !crate::persistence_replace_guard::confirm_replace_for_app(
            self,
            ReplaceFollowUp::FigmaImport(path.clone()),
        ) {
            if self.file_dialogs.is_pending() {
                self.file_dialogs.pending_figma_path = Some(path);
            } else {
                self.clear_pending_import_replace();
            }
            return;
        }
        self.spawn_approved_figma_import(path);
    }

    pub(crate) fn spawn_approved_figma_import(&mut self, path: std::path::PathBuf) {
        if !self.host.gate_collaboration_action(
            op_editor_core::CollabGateAction::ReplaceDocument,
            op_editor_core::CollabEditSource::Import,
        ) {
            self.file_dialogs.pending_figma_path = None;
            self.file_dialogs.pending_figma_output = None;
            return;
        }
        let Some(output_mode) = self.file_dialogs.pending_figma_output.take() else {
            return;
        };
        self.file_dialogs.pending_figma_path = None;
        crate::figma_import_session::cancel(&mut self.host, &mut self.current_figma_import);
        crate::html_import_session::cancel(&mut self.host, &mut self.current_html_import);
        self.current_figma_import = Some(crate::figma_import_session::spawn_approved(
            &mut self.host,
            path,
            output_mode,
        ));
        self.request_redraw(true);
    }

    pub(crate) fn spawn_approved_html_import(&mut self, path: std::path::PathBuf) {
        self.file_dialogs.pending_html_path = None;
        crate::figma_import_session::cancel(&mut self.host, &mut self.current_figma_import);
        crate::html_import_session::cancel(&mut self.host, &mut self.current_html_import);
        self.current_html_import = Some(crate::html_import_session::spawn(&mut self.host, path));
        self.request_redraw(true);
    }

    fn finish_legacy_upgrade(&mut self, choice: Option<Choice>) {
        let Some(pending) = self.file_dialogs.pending_legacy_open.take() else {
            return;
        };
        self.host.commit_pending_input_pub();
        if self.legacy_outgoing_changed(&pending) {
            self.file_dialogs.pending_legacy_open = Some(pending);
            self.file_dialogs.pending_legacy_choice = Some(choice);
            if crate::persistence_replace_guard::confirm_replace_for_app(
                self,
                ReplaceFollowUp::LegacyUpgrade,
            ) {
                // Guard approved (clean / saved / Don't Save). Install even
                // if the live revision no longer matches the parked baseline.
                self.resume_legacy_upgrade_install();
            }
            self.request_redraw(true);
            return;
        }
        if persistence::install_legacy_open(self, pending, choice) {
            self.mark_document_saved();
        }
        self.request_redraw(true);
    }

    fn legacy_outgoing_changed(&self, pending: &crate::file_dialog::PendingLegacyOpen) -> bool {
        pending.outgoing_identity != self.live_document_identity()
            || self.host.editor_state().document_revision() != pending.outgoing_revision
    }

    fn resume_legacy_upgrade_install(&mut self) {
        let Some(pending) = self.file_dialogs.pending_legacy_open.take() else {
            return;
        };
        let choice = self
            .file_dialogs
            .pending_legacy_choice
            .take()
            .unwrap_or(None);
        self.host.commit_pending_input_pub();
        if persistence::install_legacy_open(self, pending, choice) {
            self.mark_document_saved();
        }
    }

    pub(crate) fn authorize_exit_after_close(&mut self) {
        self.host.commit_pending_input_pub();
        self.file_dialogs.exit_after_close_prompt = true;
        self.file_dialogs.exit_after_close_snapshot = Some((
            self.live_document_identity(),
            self.host.editor_state().document_revision(),
        ));
    }

    pub(crate) fn cancel_exit_after_close(&mut self) {
        self.file_dialogs.pending_close_after_save = false;
        self.file_dialogs.exit_after_close_prompt = false;
        self.file_dialogs.exit_after_close_snapshot = None;
    }

    pub(crate) fn take_exit_after_close_prompt(&mut self) -> bool {
        if !self.file_dialogs.exit_after_close_prompt {
            return false;
        }
        if self.save_session.is_active() && !self.finish_background_saves() {
            self.cancel_exit_after_close();
            return false;
        }
        if self.save_session.is_active() || self.file_dialogs.is_pending() {
            return false;
        }
        self.host.commit_pending_input_pub();
        let approved = self.file_dialogs.exit_after_close_snapshot;
        let live_identity = self.live_document_identity();
        let live_revision = self.host.editor_state().document_revision();
        let identity_changed = approved.is_some_and(|(identity, _)| identity != live_identity);
        let revision_changed = approved.is_some_and(|(_, revision)| live_revision != revision);
        self.file_dialogs.exit_after_close_prompt = false;
        self.file_dialogs.exit_after_close_snapshot = None;
        if identity_changed {
            // A replacement document, even a clean one, invalidates the
            // previous close decision. Re-prompt only if the new document
            // is dirty and close is still requested.
            self.file_dialogs.pending_close_after_save = false;
            if self.document_is_dirty() {
                let _ = self.confirm_close();
            }
            return false;
        }
        if self.document_is_dirty() && revision_changed {
            self.file_dialogs.pending_close_after_save = false;
            let _ = self.confirm_close();
            return false;
        }
        true
    }

    pub(crate) fn take_exit_after_alert(&mut self) -> bool {
        if self.file_dialogs.exit_after_alert && !self.file_dialogs.is_pending() {
            self.file_dialogs.exit_after_alert = false;
            true
        } else {
            false
        }
    }
}

fn message_choice(result: DialogResult) -> Option<Choice> {
    match result {
        DialogResult::Message(choice) => choice,
        _ => None,
    }
}
