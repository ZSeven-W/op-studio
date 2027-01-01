//! Main-thread native file-dialog host. Creates a parented
//! `rfd::AsyncFileDialog` and polls the stored future on the UI thread.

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
    ExportImage,
    ExportGlb,
    ExportMotion {
        request: op_editor_core::motion_export::MotionExportRequest,
    },
    ExportDeckPdfSelection,
    ExportAllFrames,
    ExportSlideshowHtml,
    ExportPptx,
    Share,
    ImportImageOrSvg,
    PickFillImage,
    RelinkImage,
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
                | Self::PickFillImage
                | Self::RelinkImage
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
    pub(crate) exit_after_alert: bool,
    pub(crate) reload_preconfirmed: bool,
    pub(crate) pending_alert_text: Option<(String, String)>,
    pub(crate) prompt_revision: Option<(DocumentIdentity, u64)>,
    pub(crate) save_as_identity: Option<DocumentIdentity>,
    pub(crate) queued_alerts: Vec<QueuedAlert>,
    pub(crate) pending_legacy_choice: Option<Option<crate::message_dialog::Choice>>,
    #[cfg(test)]
    test_result: Option<DialogResult>,
    #[cfg(test)]
    test_choice: Option<Option<crate::message_dialog::Choice>>,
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
            exit_after_alert: false,
            reload_preconfirmed: false,
            pending_alert_text: None,
            prompt_revision: None,
            save_as_identity: None,
            queued_alerts: Vec::new(),
            pending_legacy_choice: None,
            #[cfg(test)]
            test_result: None,
            #[cfg(test)]
            test_choice: None,
            #[cfg(test)]
            test_alert: None,
        }
    }

    pub(crate) fn set_wake_proxy(&mut self, proxy: EventLoopProxy<crate::DesktopEvent>) {
        self.wake_proxy = Some(proxy);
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
        if self.completed.is_none() {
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
        window: Option<&Window>,
        purpose: DialogPurpose,
        request: crate::message_dialog::message_dialog_async::MessageRequest,
    ) -> bool {
        if self.is_pending() {
            eprintln!("openpencil-desktop: file dialog ignored: already pending");
            return false;
        }
        #[cfg(test)]
        {
            let _ = (window, request.level, request.alert);
            if let Some(buttons) = request.buttons.as_ref() {
                let _ = (&buttons.yes, &buttons.no, &buttons.cancel);
            }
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
            if let Some(choice) = self.test_choice.take() {
                self.completed = Some((purpose, DialogResult::Message(choice)));
                self.completed_identity = Some(self.document_identity);
                self.send_dialog_ready();
                return true;
            }
            // Tests never open native alerts. Deliver None so the
            // continuation applies today's fail-safe policy.
            self.completed = Some((purpose, DialogResult::Message(None)));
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
                    return true;
                }
            }
            let Some(window) = window else {
                eprintln!("openpencil-desktop: message dialog skipped: no window");
                if let Some((title, body)) = self.pending_alert_text.take() {
                    crate::message_dialog::message_dialog_async::stderr_alert(&title, &body);
                }
                return false;
            };
            let future =
                crate::message_dialog::message_dialog_async::start_rfd_message(window, &request);
            self.pending = Some(PendingDialog {
                purpose,
                work: PendingWork::Future(future),
                identity: self.document_identity,
            });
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
        self.test_choice = Some(choice);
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
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::task::Waker;

    fn sample_request() -> DialogRequest {
        DialogRequest {
            kind: DialogKind::PickFile,
            title: None,
            filters: Vec::new(),
            file_name: None,
        }
    }

    struct ManualFuture {
        ready: Arc<AtomicBool>,
        result: DialogResult,
        registered: Arc<Mutex<Option<Waker>>>,
    }

    impl Future for ManualFuture {
        type Output = DialogResult;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            if self.ready.load(Ordering::SeqCst) {
                Poll::Ready(self.result.clone())
            } else {
                *self.registered.lock().expect("waker slot") = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    #[test]
    fn start_without_window_or_test_result_returns_false_and_is_not_pending() {
        let mut host = FileDialogHost::new();
        assert!(!host.start(None, sample_request(), DialogPurpose::OpenDocument));
        assert!(!host.is_pending());
    }

    #[test]
    fn second_start_while_pending_returns_false() {
        let mut host = FileDialogHost::new();
        host.set_test_result(DialogResult::Cancelled);
        assert!(host.start(None, sample_request(), DialogPurpose::OpenDocument));
        assert!(host.is_pending());
        assert!(!host.start(None, sample_request(), DialogPurpose::ImportHtml));
        assert!(host.is_pending());
    }

    #[test]
    fn test_result_completes_on_the_next_poll() {
        let mut host = FileDialogHost::new();
        let path = PathBuf::from("/tmp/dialog-fixture.op");
        host.set_test_result(DialogResult::Path(path.clone()));
        assert!(host.start(None, sample_request(), DialogPurpose::OpenDocument));
        assert_eq!(
            host.poll(),
            Some((DialogPurpose::OpenDocument, DialogResult::Path(path)))
        );
        assert!(!host.is_pending());
        assert_eq!(host.poll(), None);
    }

    #[test]
    fn stored_completed_test_result_still_completes_on_the_next_poll() {
        let mut host = FileDialogHost::new();
        host.set_test_result(DialogResult::Cancelled);
        assert!(host.start(None, sample_request(), DialogPurpose::ImportHtml));
        assert!(host.is_pending());
        assert_eq!(
            host.poll(),
            Some((DialogPurpose::ImportHtml, DialogResult::Cancelled))
        );
    }

    #[test]
    fn pending_future_registers_dialog_ready_waker_and_completes_after_wake() {
        let mut host = FileDialogHost::new();
        let ready = Arc::new(AtomicBool::new(false));
        let registered = Arc::new(Mutex::new(None));
        host.set_test_pending(
            DialogPurpose::OpenDocument,
            Box::pin(ManualFuture {
                ready: ready.clone(),
                result: DialogResult::Cancelled,
                registered: registered.clone(),
            }),
        );
        assert!(host.is_pending());
        assert_eq!(host.poll(), None);
        let waker = registered
            .lock()
            .expect("waker slot")
            .clone()
            .expect("future registered a waker");
        assert!(!waker.will_wake(Waker::noop()));
        ready.store(true, Ordering::SeqCst);
        waker.wake();
        assert_eq!(
            host.poll(),
            Some((DialogPurpose::OpenDocument, DialogResult::Cancelled))
        );
        assert!(!host.is_pending());
    }

    #[test]
    fn test_choice_and_alert_complete_without_native_dialogs() {
        let mut host = FileDialogHost::new();
        host.set_test_choice(Some(crate::message_dialog::Choice::No));
        assert!(host.start_message(
            None,
            DialogPurpose::ConfirmClose,
            crate::message_dialog::message_dialog_async::MessageRequest {
                title: "t".into(),
                body: "b".into(),
                level: rfd::MessageLevel::Warning,
                buttons: None,
                alert: false,
            },
        ));
        assert_eq!(
            host.poll(),
            Some((
                DialogPurpose::ConfirmClose,
                DialogResult::Message(Some(crate::message_dialog::Choice::No))
            ))
        );

        host.set_test_alert(true);
        assert!(host.start_message(
            None,
            DialogPurpose::Alert,
            crate::message_dialog::message_dialog_async::MessageRequest {
                title: "t".into(),
                body: "b".into(),
                level: rfd::MessageLevel::Info,
                buttons: None,
                alert: true,
            },
        ));
        assert_eq!(
            host.poll(),
            Some((
                DialogPurpose::Alert,
                DialogResult::AlertDone { displayed: true }
            ))
        );
    }

    #[test]
    fn immediate_ready_future_is_kept_for_the_next_poll() {
        let mut host = FileDialogHost::new();
        host.set_test_pending(
            DialogPurpose::SaveAs {
                after: SaveAsAfter::Stay,
            },
            Box::pin(ManualFuture {
                ready: Arc::new(AtomicBool::new(true)),
                result: DialogResult::Path(PathBuf::from("/tmp/save.op")),
                registered: Arc::new(Mutex::new(None)),
            }),
        );
        assert!(host.is_pending());
        assert_eq!(
            host.poll(),
            Some((
                DialogPurpose::SaveAs {
                    after: SaveAsAfter::Stay
                },
                DialogResult::Path(PathBuf::from("/tmp/save.op"))
            ))
        );
    }
}
