//! Main-thread native file-dialog host. Creates a parented
//! `rfd::AsyncFileDialog` and polls the stored future on the UI thread.

use crate::message_dialog::message_dialog_async::MessageRequest;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogKind {
    PickFile,
    PickFiles,
    PickFolder,
    SaveFile,
}

#[derive(Debug, Clone)]
pub(crate) struct DialogRequest {
    pub kind: DialogKind,
    pub title: Option<String>,
    pub filters: Vec<(String, Vec<String>)>,
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DialogResult {
    Cancelled,
    Path(PathBuf),
    Paths(Vec<PathBuf>),
    Message(Option<crate::message_dialog::Choice>),
    AlertDone { displayed: bool },
}

/// Every production picker is one of these. Adding a picker means adding
/// a variant here and a match arm in `file_dialog_finish.rs`. Do not use
/// boxed callbacks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DialogPurpose {
    OpenDocument,
    ImportHtml,
    ImportFigma,
    SaveAs {
        after: SaveAsAfter,
    },
    ExportImage {
        snapshot: ExportImageSnapshot,
    },
    ExportGlb,
    ExportMotion {
        request: op_editor_core::motion_export::MotionExportRequest,
    },
    ExportDeckPdfSelection {
        boards: Vec<String>,
    },
    ExportAllFrames {
        plan: Vec<op_editor_core::export_batch::FrameExportTarget>,
        page: CapturedPage,
        scale: f32,
    },
    ExportSlideshowHtml,
    ExportPptx,
    Share,
    ImportImageOrSvg,
    PickFillImage {
        page: CapturedPage,
        node: op_editor_core::NodeId,
    },
    RelinkImage {
        page: CapturedPage,
        node: op_editor_core::NodeId,
    },
    ImportFont,
    ImportMissingFont {
        row: usize,
    },
    ImportStyle,
    ImportDesignMd,
    ExportDesignMd,
    ImportKit,
    ExportKit,
    ImportThemePreset,
    ExportThemePreset,
    ImportSshKey,
    OpenGitRepo,
    PickCloneDest,
    ImportCadDxf,
    ExportCad {
        action_debug: String,
    },
    ImportVideo {
        request: op_editor_core::video_import::NativeVideoRequest,
    },
    ImportAudio {
        request: op_editor_core::audio_request::NativeAudioRequest,
    },
    ChatAttachments,
    ExportCodegen {
        bytes: Vec<u8>,
    },
    ConfirmClose,
    ConfirmReplace {
        follow_up: crate::persistence_replace_guard::ReplaceFollowUp,
    },
    ConfirmReload {
        follow_up: crate::git_host::GitReloadFollowUp,
    },
    FigmaOverwrite {
        path: PathBuf,
    },
    LegacyUpgrade,
    UpdateAvailable {
        version: String,
    },
    Alert,
}

impl DialogPurpose {
    /// Completions that must not apply after MCP / forwarded launch
    /// replaces the open document.
    pub(crate) fn document_bound(&self) -> bool {
        !matches!(self, Self::Alert | Self::UpdateAvailable { .. })
    }

    /// Imports that mutate the live document after the input gesture ended.
    pub(crate) fn mutates_document(&self) -> bool {
        matches!(
            self,
            Self::ImportImageOrSvg
                | Self::PickFillImage { .. }
                | Self::RelinkImage { .. }
                | Self::ImportCadDxf
                | Self::ImportThemePreset
                | Self::ImportDesignMd
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveAsAfter {
    Stay,
    CloseWindow,
    OpenDocument,
    ReloadGit,
}

enum PendingWork {
    Future(Pin<Box<dyn Future<Output = DialogResult>>>),
    #[cfg(all(target_os = "linux", not(test)))]
    Linux(std::sync::Arc<std::sync::Mutex<Option<DialogResult>>>),
}

/// Live document identity captured when a dialog starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DocumentIdentity {
    pub epoch: u64,
    pub generation: u64,
}

/// Active page captured when a picker starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CapturedPage {
    pub index: usize,
    pub id: Option<String>,
}

impl CapturedPage {
    pub(crate) fn capture(state: &op_editor_core::EditorState) -> Self {
        let index = state.ui.active_page_index;
        let id = state
            .doc
            .pages
            .as_ref()
            .and_then(|pages| pages.get(index.min(pages.len().saturating_sub(1))))
            .map(|page| page.id.clone());
        Self { index, id }
    }

    pub(crate) fn resolve_index(&self, state: &op_editor_core::EditorState) -> Option<usize> {
        match state.doc.pages.as_ref() {
            Some(pages) if !pages.is_empty() => {
                if let Some(id) = self.id.as_ref() {
                    pages.iter().position(|page| page.id == *id)
                } else if self.index < pages.len() {
                    Some(self.index)
                } else {
                    None
                }
            }
            _ if self.index == 0 => Some(0),
            _ => None,
        }
    }
}

/// Export format, scale, page, and selection captured when the image picker starts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExportImageSnapshot {
    pub format: op_editor_core::ExportFormat,
    pub scale: f32,
    pub page: CapturedPage,
    pub selection: op_editor_core::SelectionState,
}

impl ExportImageSnapshot {
    pub(crate) fn capture(state: &op_editor_core::EditorState) -> Self {
        Self {
            format: state.editor_ui.export_format,
            scale: state.editor_ui.export_scale,
            page: CapturedPage::capture(state),
            selection: state.selection.clone(),
        }
    }
}

struct PendingDialog {
    purpose: DialogPurpose,
    work: PendingWork,
    identity: DocumentIdentity,
}

pub(crate) struct PendingLegacyOpen {
    pub state: op_editor_core::EditorState,
    pub source_path: PathBuf,
    pub report: op_host_services::doc_io::DocumentLoadReport,
    pub loaded_source_state: crate::figma_import_session::OutputEntryState,
    pub open_in_normal_mode: bool,
    /// Outgoing document captured when the upgrade prompt was parked.
    pub outgoing_identity: DocumentIdentity,
    pub outgoing_revision: u64,
}

pub(crate) struct QueuedAlert {
    pub title: String,
    pub body: String,
    pub level: rfd::MessageLevel,
}

#[cfg(test)]
enum TestReply {
    Choice(crate::message_dialog::Choice),
    Rfd(fn(&MessageRequest) -> rfd::MessageDialogResult),
}

pub(crate) struct FileDialogHost {
    wake_proxy: Option<EventLoopProxy<crate::DesktopEvent>>,
    pending: Option<PendingDialog>,
    completed: Option<(DialogPurpose, DialogResult)>,
    completed_identity: Option<DocumentIdentity>,
    document_identity: DocumentIdentity,
    pub(crate) pending_legacy_open: Option<PendingLegacyOpen>,
    pub(crate) pending_figma_path: Option<PathBuf>,
    pub(crate) pending_figma_output: Option<crate::figma_import_session::ImportOutputMode>,
    pub(crate) pending_html_path: Option<PathBuf>,
    pub(crate) pending_merge_resolve: Option<op_editor_core::MergeResolveState>,
    pub(crate) exit_after_close_prompt: bool,
    /// Document identity and revision approved when exit was authorized.
    pub(crate) exit_after_close_snapshot: Option<(DocumentIdentity, u64)>,
    pub(crate) exit_after_alert: bool,
    pub(crate) reload_preconfirmed: bool,
    pub(crate) pending_alert_text: Option<(String, String)>,
    pub(crate) prompt_revision: Option<(DocumentIdentity, u64)>,
    pub(crate) save_as_identity: Option<DocumentIdentity>,
    pub(crate) queued_alerts: Vec<QueuedAlert>,
    pub(crate) pending_legacy_choice: Option<Option<crate::message_dialog::Choice>>,
    pub(crate) pending_post_pull_reload: Option<DocumentIdentity>,
    pub(crate) pending_close_after_save: bool,
    pub(crate) pending_save_as_after: Option<SaveAsAfter>,
    pub(crate) pending_replace_after_save:
        Option<crate::persistence_replace_guard::ReplaceFollowUp>,
    pub(crate) pending_git_reload_follow_up: Option<crate::git_host::GitReloadFollowUp>,
    /// One forwarded or Finder path waiting for an idle host.
    pub(crate) pending_external_open: Option<PathBuf>,
    /// Last Save As write result; `None` while the write is in flight.
    pub(crate) save_as_write_ok: Option<bool>,
    /// Production starts `true` so the first native poll waits for the event loop.
    pub(crate) native_poll_deferred: bool,
    #[cfg(test)]
    test_result: Option<DialogResult>,
    #[cfg(test)]
    test_reply: Option<TestReply>,
    #[cfg(test)]
    test_alert: Option<bool>,
}

impl FileDialogHost {
    pub(crate) fn new() -> Self {
        Self {
            wake_proxy: None,
            pending: None,
            completed: None,
            completed_identity: None,
            document_identity: DocumentIdentity {
                epoch: 0,
                generation: 0,
            },
            pending_legacy_open: None,
            pending_figma_path: None,
            pending_figma_output: None,
            pending_html_path: None,
            pending_merge_resolve: None,
            exit_after_close_prompt: false,
            exit_after_close_snapshot: None,
            exit_after_alert: false,
            reload_preconfirmed: false,
            pending_alert_text: None,
            prompt_revision: None,
            save_as_identity: None,
            queued_alerts: Vec::new(),
            pending_legacy_choice: None,
            pending_post_pull_reload: None,
            pending_close_after_save: false,
            pending_save_as_after: None,
            pending_replace_after_save: None,
            pending_git_reload_follow_up: None,
            pending_external_open: None,
            save_as_write_ok: None,
            native_poll_deferred: !cfg!(test),
            #[cfg(test)]
            test_result: None,
            #[cfg(test)]
            test_reply: None,
            #[cfg(test)]
            test_alert: None,
        }
    }

    pub(crate) fn set_wake_proxy(&mut self, proxy: EventLoopProxy<crate::DesktopEvent>) {
        self.wake_proxy = Some(proxy);
    }

    /// Allow the first native poll once the event loop is running.
    pub(crate) fn clear_native_poll_deferral(&mut self) {
        self.native_poll_deferred = false;
    }

    pub(crate) fn set_document_identity(&mut self, identity: DocumentIdentity) {
        self.document_identity = identity;
    }

    pub(crate) fn completed_identity(&self) -> Option<DocumentIdentity> {
        self.completed_identity
    }

    /// Put a taken completion back so a busy collaboration capture can retry.
    pub(crate) fn restore_completed(
        &mut self,
        purpose: DialogPurpose,
        result: DialogResult,
        identity: DocumentIdentity,
    ) {
        self.completed = Some((purpose, result));
        self.completed_identity = Some(identity);
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some() || self.completed.is_some()
    }

    /// Purpose of the in-flight or just-completed dialog, if any.
    pub(crate) fn active_purpose(&self) -> Option<&DialogPurpose> {
        if let Some(pending) = self.pending.as_ref() {
            Some(&pending.purpose)
        } else {
            self.completed.as_ref().map(|(purpose, _)| purpose)
        }
    }

    pub(crate) fn queue_alert(&mut self, title: String, body: String, level: rfd::MessageLevel) {
        self.queued_alerts.push(QueuedAlert { title, body, level });
    }

    pub(crate) fn take_queued_alert(&mut self) -> Option<QueuedAlert> {
        if self.queued_alerts.is_empty() {
            None
        } else {
            Some(self.queued_alerts.remove(0))
        }
    }

    /// Returns false when a dialog is already pending, the window is missing,
    /// or the request is refused. On success the future is stored and the
    /// caller must return from the event handler.
    pub(crate) fn start(
        &mut self,
        window: Option<&Window>,
        request: DialogRequest,
        purpose: DialogPurpose,
    ) -> bool {
        if self.is_pending() {
            eprintln!("openpencil-desktop: file dialog ignored: already pending");
            return false;
        }
        #[cfg(test)]
        if let Some(result) = self.test_result.take() {
            self.completed = Some((purpose, result));
            self.completed_identity = Some(self.document_identity);
            self.send_dialog_ready();
            return true;
        }
        let Some(window) = window else {
            eprintln!("openpencil-desktop: file dialog skipped: no window");
            return false;
        };
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(title) = request.title {
            dialog = dialog.set_title(title);
        }
        for (name, extensions) in &request.filters {
            dialog = dialog.add_filter(name, extensions);
        }
        if let Some(file_name) = request.file_name {
            dialog = dialog.set_file_name(file_name);
        }
        let dialog = dialog.set_parent(window);
        let future: Pin<Box<dyn Future<Output = DialogResult>>> = match request.kind {
            DialogKind::PickFile => {
                Box::pin(async move { map_optional_handle(dialog.pick_file().await) })
            }
            DialogKind::PickFiles => Box::pin(async move {
                match dialog.pick_files().await {
                    Some(handles) => DialogResult::Paths(
                        handles
                            .into_iter()
                            .map(|handle| handle.path().to_path_buf())
                            .collect(),
                    ),
                    None => DialogResult::Cancelled,
                }
            }),
            DialogKind::PickFolder => {
                Box::pin(async move { map_optional_handle(dialog.pick_folder().await) })
            }
            DialogKind::SaveFile => {
                Box::pin(async move { map_optional_handle(dialog.save_file().await) })
            }
        };
        self.pending = Some(PendingDialog {
            purpose,
            work: PendingWork::Future(future),
            identity: self.document_identity,
        });
        // Production waits for the event loop before the first native poll.
        if self.native_poll_deferred {
            self.send_dialog_ready();
            return true;
        }
        // Register rfd's completion waker before returning to the idle loop.
        self.drive_pending();
        if self.completed.is_some() {
            self.send_dialog_ready();
        }
        true
    }

    /// Poll the pending future on the UI thread. Returns the completed
    /// `(purpose, result)` once. Does not apply document changes.
    pub(crate) fn poll(&mut self) -> Option<(DialogPurpose, DialogResult)> {
        if self.completed.is_none() && !self.native_poll_deferred {
            self.drive_pending();
        }
        let completed = self.completed.take();
        if completed.is_none() {
            self.completed_identity = None;
        }
        completed
    }

    /// Start a parented async message dialog on the shared pending lock.
    pub(crate) fn start_message(
        &mut self,
        _window: Option<&Window>,
        purpose: DialogPurpose,
        request: MessageRequest,
    ) -> bool {
        if self.is_pending() {
            eprintln!("openpencil-desktop: file dialog ignored: already pending");
            return false;
        }
        #[cfg(test)]
        {
            if request.alert {
                if let Some(displayed) = self.test_alert.take() {
                    self.pending_alert_text = Some((request.title, request.body));
                    self.completed = Some((purpose, DialogResult::AlertDone { displayed }));
                    self.completed_identity = Some(self.document_identity);
                    self.send_dialog_ready();
                    return true;
                }
                crate::message_dialog::message_dialog_async::stderr_alert(
                    &request.title,
                    &request.body,
                );
                return false;
            }
            let result = match self.test_reply.take() {
                Some(TestReply::Rfd(reply)) => request.rfd_result(reply(&request)),
                Some(TestReply::Choice(choice)) => DialogResult::Message(Some(choice)),
                // An absent answer exercises the missing-backend policy.
                None => DialogResult::Message(None),
            };
            self.completed = Some((purpose, result));
            self.completed_identity = Some(self.document_identity);
            self.send_dialog_ready();
            true
        }
        #[cfg(not(test))]
        {
            self.pending_alert_text = request
                .alert
                .then(|| (request.title.clone(), request.body.clone()));
            #[cfg(target_os = "linux")]
            {
                if crate::message_dialog::backend() != crate::message_dialog::Backend::Rfd {
                    let alert = request.alert;
                    let Some(slot) =
                        crate::message_dialog::message_dialog_async::spawn_linux_message(
                            request,
                            self.wake_proxy.clone(),
                        )
                    else {
                        if alert {
                            if let Some((title, body)) = self.pending_alert_text.take() {
                                crate::message_dialog::message_dialog_async::stderr_alert(
                                    &title, &body,
                                );
                            }
                            return false;
                        }
                        // No zenity/kdialog: deliver None so question
                        // fallbacks (save-first / numbered-copy) still run.
                        self.completed = Some((purpose, DialogResult::Message(None)));
                        self.completed_identity = Some(self.document_identity);
                        self.send_dialog_ready();
                        return true;
                    };
                    self.pending = Some(PendingDialog {
                        purpose,
                        work: PendingWork::Linux(slot),
                        identity: self.document_identity,
                    });
                    if self.native_poll_deferred {
                        self.send_dialog_ready();
                    }
                    return true;
                }
            }
            let Some(window) = _window else {
                eprintln!("openpencil-desktop: message dialog skipped: no window");
                if let Some((title, body)) = self.pending_alert_text.take() {
                    crate::message_dialog::message_dialog_async::stderr_alert(&title, &body);
                }
                return false;
            };
            let future =
                crate::message_dialog::message_dialog_async::start_rfd_message(window, request);
            self.pending = Some(PendingDialog {
                purpose,
                work: PendingWork::Future(future),
                identity: self.document_identity,
            });
            if self.native_poll_deferred {
                self.send_dialog_ready();
                return true;
            }
            self.drive_pending();
            if self.completed.is_some() {
                self.send_dialog_ready();
            }
            true
        }
    }

    #[cfg(test)]
    pub(crate) fn set_test_result(&mut self, result: DialogResult) {
        self.test_result = Some(result);
    }

    #[cfg(test)]
    pub(crate) fn set_test_choice(&mut self, choice: Option<crate::message_dialog::Choice>) {
        self.test_reply = choice.map(TestReply::Choice);
    }

    #[cfg(test)]
    pub(crate) fn set_test_rfd_reply(
        &mut self,
        reply: fn(&MessageRequest) -> rfd::MessageDialogResult,
    ) {
        self.test_reply = Some(TestReply::Rfd(reply));
    }

    #[cfg(test)]
    pub(crate) fn set_test_alert(&mut self, displayed: bool) {
        self.test_alert = Some(displayed);
    }

    fn drive_pending(&mut self) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        let result = match &mut pending.work {
            PendingWork::Future(future) => {
                let waker = dialog_ready_waker(self.wake_proxy.clone());
                let mut cx = Context::from_waker(&waker);
                match future.as_mut().poll(&mut cx) {
                    Poll::Ready(result) => Some(result),
                    Poll::Pending => None,
                }
            }
            #[cfg(all(target_os = "linux", not(test)))]
            PendingWork::Linux(slot) => {
                crate::message_dialog::message_dialog_async::poll_linux(slot)
            }
        };
        if let Some(result) = result {
            let purpose = pending.purpose.clone();
            let identity = pending.identity;
            self.pending = None;
            self.completed = Some((purpose, result));
            self.completed_identity = Some(identity);
        }
    }

    fn send_dialog_ready(&self) {
        if let Some(proxy) = self.wake_proxy.as_ref() {
            let _ = proxy.send_event(crate::DesktopEvent::DialogReady);
        }
    }
}

fn map_optional_handle(handle: Option<rfd::FileHandle>) -> DialogResult {
    match handle {
        Some(handle) => DialogResult::Path(handle.path().to_path_buf()),
        None => DialogResult::Cancelled,
    }
}

fn dialog_ready_waker(proxy: Option<EventLoopProxy<crate::DesktopEvent>>) -> Waker {
    let ptr = Arc::into_raw(Arc::new(proxy)) as *const ();
    unsafe { Waker::from_raw(RawWaker::new(ptr, &DIALOG_READY_VTABLE)) }
}

static DIALOG_READY_VTABLE: RawWakerVTable =
    RawWakerVTable::new(clone_wake, wake_dialog, wake_dialog_by_ref, drop_wake);

unsafe fn clone_wake(ptr: *const ()) -> RawWaker {
    let arc = unsafe { Arc::from_raw(ptr as *const Option<EventLoopProxy<crate::DesktopEvent>>) };
    let cloned = Arc::clone(&arc);
    std::mem::forget(arc);
    RawWaker::new(Arc::into_raw(cloned) as *const (), &DIALOG_READY_VTABLE)
}

unsafe fn wake_dialog(ptr: *const ()) {
    let proxy = unsafe { Arc::from_raw(ptr as *const Option<EventLoopProxy<crate::DesktopEvent>>) };
    send_dialog_ready(proxy.as_ref().as_ref());
}

unsafe fn wake_dialog_by_ref(ptr: *const ()) {
    let proxy = unsafe { &*(ptr as *const Option<EventLoopProxy<crate::DesktopEvent>>) };
    send_dialog_ready(proxy.as_ref());
}

unsafe fn drop_wake(ptr: *const ()) {
    unsafe {
        drop(Arc::from_raw(
            ptr as *const Option<EventLoopProxy<crate::DesktopEvent>>,
        ))
    };
}

fn send_dialog_ready(proxy: Option<&EventLoopProxy<crate::DesktopEvent>>) {
    if let Some(proxy) = proxy {
        let _ = proxy.send_event(crate::DesktopEvent::DialogReady);
    }
}

#[cfg(test)]
impl FileDialogHost {
    fn set_test_pending(
        &mut self,
        purpose: DialogPurpose,
        future: Pin<Box<dyn Future<Output = DialogResult>>>,
    ) {
        self.pending = Some(PendingDialog {
            purpose,
            work: PendingWork::Future(future),
            identity: self.document_identity,
        });
        self.drive_pending();
        if self.completed.is_some() {
            self.send_dialog_ready();
        }
    }
}

#[cfg(test)]
#[path = "file_dialog_tests.rs"]
mod tests;
