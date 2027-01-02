//! Build and complete native message dialogs without blocking the UI
//! handler. macOS / Windows poll `rfd::AsyncMessageDialog`; Linux waits
//! on zenity/kdialog on a worker and delivers `DialogReady`.

use crate::file_dialog::DialogResult;
use crate::message_dialog;
use crate::message_dialog::ThreeButtons;
use rfd::MessageButtons;
use rfd::MessageLevel;
#[cfg(not(test))]
use std::future::Future;
#[cfg(not(test))]
use std::pin::Pin;
#[cfg(all(target_os = "linux", not(test)))]
use std::sync::{Arc, Mutex};
#[cfg(all(target_os = "linux", not(test)))]
use winit::event_loop::EventLoopProxy;
#[cfg(not(test))]
use winit::window::Window;

#[derive(Clone)]
pub(crate) struct MessageRequest {
    pub title: String,
    pub body: String,
    pub level: MessageLevel,
    pub buttons: Option<OwnedThreeButtons>,
    pub alert: bool,
}

#[derive(Clone)]
pub(crate) struct OwnedThreeButtons {
    pub yes: String,
    pub no: String,
    pub cancel: String,
}

impl OwnedThreeButtons {
    pub(crate) fn from_labels(buttons: ThreeButtons<'_>) -> Self {
        Self {
            yes: buttons.yes.to_string(),
            no: buttons.no.to_string(),
            cancel: buttons.cancel.to_string(),
        }
    }

    fn as_labels(&self) -> ThreeButtons<'_> {
        ThreeButtons {
            yes: &self.yes,
            no: &self.no,
            cancel: &self.cancel,
        }
    }
}

impl MessageRequest {
    pub(crate) fn rfd_buttons(&self) -> MessageButtons {
        if self.alert {
            MessageButtons::Ok
        } else if let Some(labels) = &self.buttons {
            MessageButtons::YesNoCancelCustom(
                labels.yes.clone(),
                labels.no.clone(),
                labels.cancel.clone(),
            )
        } else {
            MessageButtons::YesNo
        }
    }

    pub(crate) fn rfd_result(&self, result: rfd::MessageDialogResult) -> DialogResult {
        if self.alert {
            DialogResult::AlertDone { displayed: true }
        } else {
            DialogResult::Message(Some(message_dialog::choice_from_rfd_result(
                result,
                self.buttons.as_ref().map(OwnedThreeButtons::as_labels),
            )))
        }
    }
}

#[cfg(not(test))]
pub(crate) fn start_rfd_message(
    window: &Window,
    request: MessageRequest,
) -> Pin<Box<dyn Future<Output = DialogResult>>> {
    let dialog = rfd::AsyncMessageDialog::default()
        .set_title(&request.title)
        .set_description(&request.body)
        .set_level(request.level)
        .set_buttons(request.rfd_buttons())
        .set_parent(window);
    Box::pin(async move { request.rfd_result(dialog.show().await) })
}

#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn spawn_linux_message(
    request: MessageRequest,
    proxy: Option<EventLoopProxy<crate::DesktopEvent>>,
) -> Option<Arc<Mutex<Option<DialogResult>>>> {
    match message_dialog::backend() {
        message_dialog::Backend::Unavailable | message_dialog::Backend::Rfd => None,
        backend => {
            let slot = Arc::new(Mutex::new(None));
            let worker_slot = Arc::clone(&slot);
            std::thread::spawn(move || {
                let result = run_linux_request(backend, &request);
                if let Ok(mut guard) = worker_slot.lock() {
                    *guard = Some(result);
                }
                if let Some(proxy) = proxy {
                    let _ = proxy.send_event(crate::DesktopEvent::DialogReady);
                }
            });
            Some(slot)
        }
    }
}

#[cfg(all(target_os = "linux", not(test)))]
fn run_linux_request(backend: message_dialog::Backend, request: &MessageRequest) -> DialogResult {
    if request.alert {
        let displayed =
            message_dialog::run_linux_alert(backend, &request.title, &request.body, request.level);
        return DialogResult::AlertDone { displayed };
    }
    DialogResult::Message(message_dialog::run_linux_ask(
        backend,
        &request.title,
        &request.body,
        request.level,
        request.buttons.as_ref().map(OwnedThreeButtons::as_labels),
    ))
}

#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn poll_linux(slot: &Arc<Mutex<Option<DialogResult>>>) -> Option<DialogResult> {
    slot.lock().ok().and_then(|mut guard| guard.take())
}

pub(crate) fn stderr_alert(title: &str, body: &str) {
    eprintln!("openpencil-desktop: {title}: {body}");
}
