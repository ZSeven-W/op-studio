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
