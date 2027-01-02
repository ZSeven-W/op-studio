//! Poll a completed native dialog and apply it on the UI thread.

use crate::file_dialog::DialogPurpose;

impl crate::DesktopApp {
    pub(crate) fn poll_file_dialog(&mut self) {
        self.bind_dialog_context();
        let Some((purpose, result)) = self.file_dialogs.poll() else {
            self.retry_parked_save_as_follow_up();
            self.retry_parked_post_pull_reload();
            self.retry_parked_external_open();
            return;
        };
        let completed_identity = self
            .file_dialogs
            .completed_identity()
            .unwrap_or_else(|| self.live_document_identity());
        if purpose.document_bound() && completed_identity != self.live_document_identity() {
            self.drop_stale_dialog_completion(purpose);
            self.show_queued_alert_if_idle();
            self.retry_parked_save_as_follow_up();
            self.retry_parked_post_pull_reload();
            self.retry_parked_external_open();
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
        self.retry_parked_save_as_follow_up();
        self.retry_parked_post_pull_reload();
        self.retry_parked_external_open();
        self.request_redraw(true);
    }

    fn retry_parked_external_open(&mut self) {
        if self.file_dialogs.is_pending() {
            return;
        }
        if self.drain_forwarded_files() || self.drain_opened_files() {
            self.request_redraw(true);
        }
    }

    fn retry_parked_save_as_follow_up(&mut self) {
        if self.file_dialogs.pending_save_as_after.is_some()
            && !self.file_dialogs.is_pending()
            && !self.save_session.is_active()
        {
            if let Some(save_ok) = self.file_dialogs.save_as_write_ok {
                self.continue_after_save_as_write(save_ok);
            }
        }
    }

    fn drop_stale_dialog_completion(&mut self, purpose: DialogPurpose) {
        if let DialogPurpose::SaveAs { after } = purpose {
            // Identity changed: clear Save As follow-up, but do not
            // restore merge UI onto the replacement document.
            self.clear_save_as_follow_up_for_identity(after, false);
        }
        if matches!(purpose, DialogPurpose::ConfirmReload { .. }) {
            self.file_dialogs.pending_merge_resolve = None;
        }
        if matches!(
            purpose,
            DialogPurpose::FigmaOverwrite { .. } | DialogPurpose::ImportFigma
        ) {
            self.file_dialogs.pending_figma_path = None;
            self.file_dialogs.pending_figma_output = None;
        }
        if matches!(purpose, DialogPurpose::ImportHtml) {
            self.file_dialogs.pending_html_path = None;
        }
        if let DialogPurpose::ConfirmReplace { follow_up } = &purpose {
            match follow_up {
                crate::persistence_replace_guard::ReplaceFollowUp::FigmaImport(_) => {
                    self.file_dialogs.pending_figma_path = None;
                    self.file_dialogs.pending_figma_output = None;
                }
                crate::persistence_replace_guard::ReplaceFollowUp::HtmlImport(_) => {
                    self.file_dialogs.pending_html_path = None;
                }
                _ => {}
            }
        }
    }

    fn retry_parked_post_pull_reload(&mut self) {
        let Some(parked) = self.file_dialogs.pending_post_pull_reload else {
            return;
        };
        if parked != self.live_document_identity() {
            self.file_dialogs.pending_post_pull_reload = None;
            return;
        }
        if self.file_dialogs.is_pending() {
            return;
        }
        self.file_dialogs.pending_post_pull_reload = None;
        self.request_post_pull_reload(true);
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
}
