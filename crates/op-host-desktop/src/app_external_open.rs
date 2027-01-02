//! Finder / second-launch document opens. Park one path while a native
//! dialog owns the host, then retry from `poll_file_dialog` when idle.

use crate::persistence_replace_guard::ExternalOpen;
use crate::{persistence, DesktopApp};
use std::path::PathBuf;

impl DesktopApp {
    /// Open documents macOS delivered through the open-documents
    /// Apple event — a Finder double-click, `open file.op`, or a file
    /// dropped on the Dock icon. macOS routes these out-of-band of
    /// argv; the `casement` winit fork captures them and this drains
    /// the buffer. The single-window editor opens the first supported
    /// document and logs any extras. Returns `true` when a document
    /// was opened. A no-op on non-macOS (the buffer is always empty).
    pub(crate) fn drain_opened_files(&mut self) -> bool {
        // Finder / Apple-event opens can arrive before `resumed` creates
        // the window. Leave them in the platform buffer until a parent
        // window exists so overwrite prompts can actually start.
        if self.window.is_none() {
            return false;
        }
        self.bind_dialog_context();
        if self.file_dialogs.is_pending() {
            // Leave the platform buffer intact until the host is idle.
            return false;
        }
        #[cfg(target_os = "macos")]
        {
            let mut opened = false;
            if let Some(path) = self.file_dialogs.pending_external_open.take() {
                opened = self.open_external_document(path);
            }
            for path in winit::platform::macos::drain_opened_file_urls() {
                let is_op = op_host_services::doc_io::is_supported_document(&path);
                let is_fig = op_host_services::doc_io::is_supported_figma_import(&path);
                let is_html = op_host_services::doc_io::is_supported_html_import(&path);
                if !is_op && !is_fig && !is_html {
                    continue;
                }
                if opened {
                    eprintln!(
                        "openpencil-desktop: ignoring extra opened file \
                         (single-window editor): {}",
                        path.display()
                    );
                    continue;
                }
                if is_fig {
                    // `.fig` / HTML / ZIP imports run the unsaved-changes
                    // guard inside `begin_*_import` (avoiding a double prompt).
                    opened = self.begin_figma_import(path);
                } else if is_html {
                    opened = self.begin_html_import(path);
                } else {
                    match self.confirm_external_open(&path) {
                        ExternalOpen::AlreadyOpen => {
                            opened = true;
                            continue;
                        }
                        ExternalOpen::Keep => continue,
                        ExternalOpen::Replace => {}
                    }
                    if persistence::open_path(
                        &mut self.host,
                        path,
                        &mut self.current_path,
                        self.window.as_ref(),
                    ) {
                        self.mark_document_saved();
                        opened = true;
                    }
                }
            }
            opened
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some(path) = self.file_dialogs.pending_external_open.take() {
                self.open_external_document(path)
            } else {
                false
            }
        }
    }

    /// Drain documents forwarded by second-launch processes
    /// (`single_instance`) and open them in this window. Cross-platform
    /// analogue of `drain_opened_files` (which only covers the macOS
    /// Apple-event path). Returns true when a document was opened.
    pub(crate) fn drain_forwarded_files(&mut self) -> bool {
        self.bind_dialog_context();
        if self.file_dialogs.is_pending() {
            self.park_one_forwarded_file();
            return false;
        }
        let mut opened = false;
        if let Some(path) = self.file_dialogs.pending_external_open.take() {
            opened = self.open_external_document(path);
        }
        let paths: Vec<PathBuf> = match self.forwarded_files.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => return opened,
        };
        for path in paths {
            let is_op = op_host_services::doc_io::is_supported_document(&path);
            let is_fig = op_host_services::doc_io::is_supported_figma_import(&path);
            let is_html = op_host_services::doc_io::is_supported_html_import(&path);
            if (!is_op && !is_fig && !is_html) || !path.is_file() {
                continue;
            }
            // Single-window editor: the first forwarded document wins, the
            // rest are ignored (mirrors `drain_opened_files`).
            if opened {
                continue;
            }
            opened = self.open_external_document(path);
        }
        opened
    }

    fn park_one_forwarded_file(&mut self) {
        if self.file_dialogs.pending_external_open.is_some() {
            return;
        }
        let Ok(mut queue) = self.forwarded_files.lock() else {
            return;
        };
        while let Some(path) = queue.pop_front() {
            let supported = op_host_services::doc_io::is_supported_document(&path)
                || op_host_services::doc_io::is_supported_figma_import(&path)
                || op_host_services::doc_io::is_supported_html_import(&path);
            if supported && path.is_file() {
                self.file_dialogs.pending_external_open = Some(path);
                return;
            }
        }
    }

    fn open_external_document(&mut self, path: PathBuf) -> bool {
        let is_fig = op_host_services::doc_io::is_supported_figma_import(&path);
        let is_html = op_host_services::doc_io::is_supported_html_import(&path);
        if is_fig {
            return self.begin_figma_import(path);
        }
        if is_html {
            return self.begin_html_import(path);
        }
        match self.confirm_external_open(&path) {
            ExternalOpen::AlreadyOpen => true,
            ExternalOpen::Keep => false,
            ExternalOpen::Replace => {
                if persistence::open_path(
                    &mut self.host,
                    path,
                    &mut self.current_path,
                    self.window.as_ref(),
                ) {
                    self.mark_document_saved();
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Unsaved-changes guard for documents handed in from outside the
    /// window (drop, second launch, Finder double-click).
    pub(crate) fn confirm_external_open(&mut self, path: &std::path::Path) -> ExternalOpen {
        let _ = crate::message_dialog::ask_three;
        crate::persistence_replace_guard::confirm_external_open_for_app(self, path)
    }

    /// Bring the editor window to the foreground — used when a second launch
    /// forwards (or just pings) this instance so the user sees the document
    /// surface in the running window.
    pub(crate) fn raise_window(&self) {
        if let Some(window) = self.window.as_ref() {
            window.set_minimized(false);
            window.focus_window();
        }
    }
}
