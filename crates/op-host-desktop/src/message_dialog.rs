//! Native message dialogs with a working Linux fallback chain.
//!
//! `rfd`'s default Linux backend (xdg-desktop-portal) only routes
//! *file* dialogs through the portal API; *message* dialogs shell out
//! to `zenity`. On desktops without `zenity` (KDE ships `kdialog`
//! instead) rfd logs to a logger nobody installed and returns
//! `Cancel` — so the unsaved-changes prompt silently swallowed the
//! window close and the app could only be exited via kill (#197).
//!
//! Every message dialog in this crate goes through here. On Linux the
//! helper tool is probed once per process (`zenity`, then `kdialog`)
//! and then driven directly — not through rfd — so a runtime failure
//! is *detectable*: a missing backend delivers `None` to the
//! continuation instead of a fabricated `Cancel`, and each call site
//! applies an explicit safe policy. `alert` degrades to stderr so a
//! message is never lost silently. macOS / Windows keep the stock rfd
//! native dialogs, shown asynchronously through the shared file-dialog
//! host lock.

use crate::file_dialog::{DialogPurpose, FileDialogHost};
use rfd::{MessageDialogResult, MessageLevel};
use std::cell::{Cell, RefCell};
use winit::window::Window;

#[path = "message_dialog_async.rs"]
pub(crate) mod message_dialog_async;

thread_local! {
    static BOUND_HOST: RefCell<Option<*mut FileDialogHost>> = const { RefCell::new(None) };
    // Rebind from DesktopApp on every UI-thread turn. Storing the window
    // without a raw pointer would require threading it through every
    // persistence helper; rebind-every-turn remains the mitigation.
    static BOUND_WINDOW: Cell<*const Window> = const { Cell::new(std::ptr::null()) };
}

/// Bind the desktop dialog host for the current UI-thread turn so
/// `ask_*` / `alert` can start without threading the host through
/// every persistence helper.
pub(crate) fn bind_dialog_context(host: &mut FileDialogHost, window: Option<&Window>) {
    BOUND_HOST.with(|slot| *slot.borrow_mut() = Some(host as *mut FileDialogHost));
    BOUND_WINDOW.with(|slot| {
        slot.set(
            window
                .map(|window| window as *const Window)
                .unwrap_or(std::ptr::null()),
        );
    });
}

/// Drop the thread-local binding. Called from `DesktopApp`'s drop so a
/// reused test thread cannot dereference a freed host. Always clears
/// both slots: moving the app must not leave a stale pointer behind.
pub(crate) fn unbind_dialog_context() {
    BOUND_HOST.with(|slot| *slot.borrow_mut() = None);
    BOUND_WINDOW.with(|slot| slot.set(std::ptr::null()));
}

pub(crate) fn with_bound_host<R>(
    f: impl FnOnce(&mut FileDialogHost, Option<&Window>) -> R,
) -> Option<R> {
    let host_ptr = BOUND_HOST.with(|slot| *slot.borrow())?;
    let window_ptr = BOUND_WINDOW.with(Cell::get);
    // SAFETY: DesktopApp binds the host for the current UI-thread turn
    // and does not re-enter bind while the previous borrow is live.
    unsafe {
        let host = &mut *host_ptr;
        let window = if window_ptr.is_null() {
            None
        } else {
            Some(&*window_ptr)
        };
        Some(f(host, window))
    }
}

/// Answer to a `Yes / No (/ Cancel)` prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Yes,
    No,
    Cancel,
}

/// Localized labels for a three-way prompt. Results still map to
/// [`Choice::{Yes,No,Cancel}`] regardless of the visible text.
#[derive(Clone, Copy)]
pub(crate) struct ThreeButtons<'a> {
    pub yes: &'a str,
    pub no: &'a str,
    pub cancel: &'a str,
}

/// Start a three-way prompt. Returns immediately; the answer arrives
/// later in `poll_file_dialog`. `false` means the dialog did not start.
pub(crate) fn ask_three(
    purpose: DialogPurpose,
    title: &str,
    body: &str,
    level: MessageLevel,
    buttons: ThreeButtons<'_>,
) -> bool {
    start_ask(purpose, title, body, level, Some(buttons))
}

/// Start a two-way prompt. The answer never resolves to Cancel.
pub(crate) fn ask_yes_no(
    purpose: DialogPurpose,
    title: &str,
    body: &str,
    level: MessageLevel,
) -> bool {
    start_ask(purpose, title, body, level, None)
}

/// Start a one-button informational dialog. Degrades to stderr when
/// the dialog could not be displayed so the message is never lost.
pub(crate) fn alert(title: &str, body: &str, level: MessageLevel) {
    let outcome = with_bound_host(|host, window| {
        if host.is_pending() {
            host.queue_alert(title.to_string(), body.to_string(), level);
            return true;
        }
        host.start_message(
            window,
            DialogPurpose::Alert,
            message_dialog_async::MessageRequest {
                title: title.to_string(),
                body: body.to_string(),
                level,
                buttons: None,
                alert: true,
            },
        )
    });
    if !outcome.unwrap_or(false) {
        eprintln!("openpencil-desktop: {title}: {body}");
    }
}

fn start_ask(
    purpose: DialogPurpose,
    title: &str,
    body: &str,
    level: MessageLevel,
    buttons: Option<ThreeButtons<'_>>,
) -> bool {
    with_bound_host(|host, window| {
        host.start_message(
            window,
            purpose,
            message_dialog_async::MessageRequest {
                title: title.to_string(),
                body: body.to_string(),
                level,
                buttons: buttons.map(message_dialog_async::OwnedThreeButtons::from_labels),
                alert: false,
            },
        )
    })
    .unwrap_or(false)
}

#[cfg_attr(any(not(target_os = "linux"), test), allow(dead_code))]
pub(crate) fn run_linux_ask(
    backend: Backend,
    title: &str,
    body: &str,
    level: MessageLevel,
    buttons: Option<ThreeButtons<'_>>,
) -> Option<Choice> {
    match backend {
        Backend::Zenity => {
            // Same grammar rfd's zenity backend uses: the stock
            // buttons are Yes / Cancel(-labelled No); the three-way
            // form adds an `--extra-button`, which exits 1 and
            // prints its label to stdout.
            let mut args = vec!["--question", "--title", title, "--text", body];
            if let Some(labels) = buttons {
                args.extend_from_slice(&[
                    "--ok-label",
                    labels.yes,
                    "--extra-button",
                    labels.no,
                    "--cancel-label",
                    labels.cancel,
                ]);
            }
            let (code, stdout) = run_tool("zenity", &args)?;
            choice_from_zenity_question(code, &stdout, buttons.is_some())
        }
        Backend::Kdialog => {
            let flag = kdialog_question_flag(level, buttons.is_some());
            let mut args = vec!["--title", title];
            if let Some(labels) = buttons {
                args.extend_from_slice(&[
                    "--yes-label",
                    labels.yes,
                    "--no-label",
                    labels.no,
                    "--cancel-label",
                    labels.cancel,
                ]);
            }
            args.extend_from_slice(&[flag, body]);
            let (code, _) = run_tool("kdialog", &args)?;
            choice_from_kdialog_code(code, buttons.is_some())
        }
        Backend::Rfd | Backend::Unavailable => None,
    }
}

#[cfg_attr(any(not(target_os = "linux"), test), allow(dead_code))]
pub(crate) fn run_linux_alert(
    backend: Backend,
    title: &str,
    body: &str,
    level: MessageLevel,
) -> bool {
    match backend {
        Backend::Zenity => run_tool(
            "zenity",
            &[zenity_alert_flag(level), "--title", title, "--text", body],
        )
        .is_some_and(|(code, _)| alert_was_displayed(code)),
        Backend::Kdialog => run_tool(
            "kdialog",
            &["--title", title, kdialog_alert_flag(level), body],
        )
        .is_some_and(|(code, _)| alert_was_displayed(code)),
        Backend::Rfd | Backend::Unavailable => false,
    }
}

/// rfd reports custom three-way labels as `Custom(...)`. Stock Yes/No
/// prompts still return `Yes` / `No`. Window close maps to Cancel.
pub(crate) fn choice_from_rfd_result(
    result: MessageDialogResult,
    buttons: Option<ThreeButtons<'_>>,
) -> Choice {
    match result {
        MessageDialogResult::Yes | MessageDialogResult::Ok => Choice::Yes,
        MessageDialogResult::No => Choice::No,
        MessageDialogResult::Custom(label) => {
            if let Some(labels) = buttons {
                if label == labels.yes {
                    Choice::Yes
                } else if label == labels.no {
                    Choice::No
                } else {
                    Choice::Cancel
                }
            } else {
                Choice::Cancel
            }
        }
        _ => Choice::Cancel,
    }
}

/// Which dialog machinery this system drives. Only one platform's
/// probe constructs each variant, but every platform compiles the
/// full match arms — hence the blanket dead-code allowance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum Backend {
    /// Stock rfd path — native dialogs on macOS / Windows.
    Rfd,
    /// Drive `zenity` directly (Linux, GNOME-family desktops).
    Zenity,
    /// Drive `kdialog` directly (Linux without zenity, e.g. KDE).
    Kdialog,
    /// No way to show a message dialog on this system.
    Unavailable,
}

#[cfg(not(target_os = "linux"))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn backend() -> Backend {
    Backend::Rfd
}

#[cfg(target_os = "linux")]
pub(crate) fn backend() -> Backend {
    use std::sync::OnceLock;
    static BACKEND: OnceLock<Backend> = OnceLock::new();
    *BACKEND.get_or_init(|| {
        if tool_answers_version("zenity") {
            Backend::Zenity
        } else if tool_answers_version("kdialog") {
            Backend::Kdialog
        } else {
            Backend::Unavailable
        }
    })
}

/// Probe `<tool> --version` with a hard cap so a wedged binary can't
/// hang the UI operation that triggered the first dialog.
#[cfg(target_os = "linux")]
fn tool_answers_version(tool: &str) -> bool {
    let child = std::process::Command::new(tool)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return false;
    };
    for _ in 0..40 {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    false
}

/// Blocking dialog-tool invocation; returns `(exit_code, stdout)`, or
/// `None` when the tool could not be run at all.
#[cfg_attr(any(not(target_os = "linux"), test), allow(dead_code))]
fn run_tool(tool: &str, args: &[&str]) -> Option<(i32, String)> {
    let output = std::process::Command::new(tool)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let code = output.status.code()?;
    Some((code, String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// `kdialog` question flag for the prompt shape + level. Questions
/// only have warning variants, so Info/Error use the plain forms.
fn kdialog_question_flag(level: MessageLevel, three_way: bool) -> &'static str {
    match (level, three_way) {
        (MessageLevel::Warning, true) => "--warningyesnocancel",
        (MessageLevel::Warning, false) => "--warningyesno",
        (_, true) => "--yesnocancel",
        (_, false) => "--yesno",
    }
}

/// `kdialog` one-button flag per severity.
fn kdialog_alert_flag(level: MessageLevel) -> &'static str {
    match level {
        MessageLevel::Error => "--error",
        MessageLevel::Warning => "--sorry",
        MessageLevel::Info => "--msgbox",
    }
}

/// `zenity` one-button flag per severity.
fn zenity_alert_flag(level: MessageLevel) -> &'static str {
    match level {
        MessageLevel::Error => "--error",
        MessageLevel::Warning => "--warning",
        MessageLevel::Info => "--info",
    }
}

/// kdialog exit codes: 0 = Yes, 1 = No, 2 = Cancel (Esc / window
/// close land on the dialog's reject code within this range). Any
/// other code means kdialog itself failed — that is a backend
/// failure (`None`), NOT a user answer: mapping it to Cancel would
/// let a broken kdialog swallow the window close again (#197).
fn choice_from_kdialog_code(code: i32, three_way: bool) -> Option<Choice> {
    match (code, three_way) {
        (0, _) => Some(Choice::Yes),
        (1, _) => Some(Choice::No),
        (2, true) => Some(Choice::Cancel),
        _ => None,
    }
}

/// zenity `--question` outcome: exit 0 = Yes; exit 1 = the extra
/// button when it printed a non-empty label to stdout, else Cancel
/// (three-way) / No (two-way). Custom labels are accepted as-is —
/// the mapper does not require stdout to equal `"No"`. Any other
/// exit code is a backend failure (`None`), not a user answer.
fn choice_from_zenity_question(code: i32, stdout: &str, three_way: bool) -> Option<Choice> {
    match code {
        0 => Some(Choice::Yes),
        1 if three_way && !stdout.trim().is_empty() => Some(Choice::No),
        1 if three_way => Some(Choice::Cancel),
        1 => Some(Choice::No),
        _ => None,
    }
}

/// One-button dialogs report 0 on OK; some tools report 1 when the
/// window is dismissed — both mean the user saw the message.
fn alert_was_displayed(code: i32) -> bool {
    code == 0 || code == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn question_flags_match_kdialog_grammar() {
        assert_eq!(
            kdialog_question_flag(MessageLevel::Warning, true),
            "--warningyesnocancel"
        );
        assert_eq!(
            kdialog_question_flag(MessageLevel::Warning, false),
            "--warningyesno"
        );
        assert_eq!(
            kdialog_question_flag(MessageLevel::Info, true),
            "--yesnocancel"
        );
        assert_eq!(kdialog_question_flag(MessageLevel::Error, false), "--yesno");
    }

    #[test]
    fn alert_flags_match_tool_grammar() {
        assert_eq!(kdialog_alert_flag(MessageLevel::Error), "--error");
        assert_eq!(kdialog_alert_flag(MessageLevel::Warning), "--sorry");
        assert_eq!(kdialog_alert_flag(MessageLevel::Info), "--msgbox");
        assert_eq!(zenity_alert_flag(MessageLevel::Error), "--error");
        assert_eq!(zenity_alert_flag(MessageLevel::Warning), "--warning");
        assert_eq!(zenity_alert_flag(MessageLevel::Info), "--info");
    }

    #[test]
    fn kdialog_exit_codes_map_to_choices() {
        assert_eq!(choice_from_kdialog_code(0, true), Some(Choice::Yes));
        assert_eq!(choice_from_kdialog_code(1, true), Some(Choice::No));
        assert_eq!(choice_from_kdialog_code(2, true), Some(Choice::Cancel));
        assert_eq!(choice_from_kdialog_code(0, false), Some(Choice::Yes));
        assert_eq!(choice_from_kdialog_code(1, false), Some(Choice::No));
    }

    #[test]
    fn a_failed_kdialog_is_a_backend_failure_not_an_answer() {
        // A bogus Cancel here is exactly the #197 swallow — the call
        // site must see None and take its explicit fallback instead.
        assert_eq!(choice_from_kdialog_code(254, true), None);
        assert_eq!(choice_from_kdialog_code(-1, true), None);
        assert_eq!(choice_from_kdialog_code(2, false), None);
        assert_eq!(choice_from_kdialog_code(127, false), None);
    }

    #[test]
    fn zenity_question_outcomes_map_to_choices() {
        assert_eq!(choice_from_zenity_question(0, "", true), Some(Choice::Yes));
        assert_eq!(
            choice_from_zenity_question(1, "No\n", true),
            Some(Choice::No)
        );
        assert_eq!(
            choice_from_zenity_question(1, "", true),
            Some(Choice::Cancel)
        );
        assert_eq!(choice_from_zenity_question(0, "", false), Some(Choice::Yes));
        assert_eq!(choice_from_zenity_question(1, "", false), Some(Choice::No));
    }

    #[test]
    fn zenity_custom_no_label_maps_to_no() {
        assert_eq!(
            choice_from_zenity_question(1, "Don't Save\n", true),
            Some(Choice::No)
        );
        assert_eq!(
            choice_from_zenity_question(1, "Numbered Copy\n", true),
            Some(Choice::No)
        );
        assert_eq!(
            choice_from_zenity_question(1, "Keep Both\n", true),
            Some(Choice::No)
        );
    }

    #[test]
    fn rfd_custom_labels_map_to_choices() {
        let buttons = ThreeButtons {
            yes: "Save",
            no: "Don't Save",
            cancel: "Cancel",
        };
        assert_eq!(
            choice_from_rfd_result(MessageDialogResult::Custom("Save".into()), Some(buttons)),
            Choice::Yes
        );
        assert_eq!(
            choice_from_rfd_result(
                MessageDialogResult::Custom("Don't Save".into()),
                Some(buttons)
            ),
            Choice::No
        );
        assert_eq!(
            choice_from_rfd_result(MessageDialogResult::Custom("Cancel".into()), Some(buttons)),
            Choice::Cancel
        );
        assert_eq!(
            choice_from_rfd_result(MessageDialogResult::Cancel, Some(buttons)),
            Choice::Cancel
        );
    }

    fn prompt_app(
        reply: fn(&message_dialog_async::MessageRequest) -> MessageDialogResult,
    ) -> crate::DesktopApp {
        let mut app = crate::DesktopApp::new(None);
        app.host.editor_state_mut().editor_ui.locale = op_editor_core::Locale::EnUs;
        app.file_dialogs.set_test_rfd_reply(reply);
        app
    }

    fn assert_actions(
        request: &message_dialog_async::MessageRequest,
        primary: &str,
        secondary: &str,
    ) {
        let buttons = request.rfd_buttons();
        let rfd::MessageButtons::YesNoCancelCustom(yes, no, cancel) = &buttons else {
            panic!("expected three labeled actions, got {buttons:?}");
        };
        assert_eq!(
            [yes.as_str(), no.as_str(), cancel.as_str()],
            [primary, secondary, "Cancel"]
        );
    }

    #[test]
    fn close_prompt_dont_save_allows_exit_only_after_the_reply() {
        let mut app = prompt_app(|request| {
            assert_actions(request, "Save", "Don't Save");
            MessageDialogResult::Custom("Don't Save".into())
        });
        app.host.editor_state_mut().mark_document_changed();
        assert!(!app.confirm_close());
        assert!(!app.take_exit_after_close_save());
        app.poll_file_dialog();
        assert!(app.take_exit_after_close_save());
        assert!(app.current_path.is_none());
    }

    #[test]
    fn new_prompt_save_opens_save_as_before_replacing_an_untitled_document() {
        use crate::file_dialog::{DialogResult, SaveAsAfter};
        let mut app = prompt_app(|request| {
            assert_actions(request, "Save", "Don't Save");
            MessageDialogResult::Custom("Save".into())
        });
        app.host.editor_state_mut().mark_document_changed();
        let original = app.live_document_identity();
        app.run_file_action(op_editor_core::editor_ui_state::FileAction::New);
        app.file_dialogs.set_test_result(DialogResult::Cancelled);
        app.poll_file_dialog();
        assert_eq!(
            app.file_dialogs.active_purpose(),
            Some(&DialogPurpose::SaveAs {
                after: SaveAsAfter::OpenDocument
            })
        );
        app.poll_file_dialog();
        assert_eq!(app.live_document_identity(), original);
        assert!(app.document_is_dirty());
    }

    #[test]
    fn git_reload_prompt_cancel_keeps_the_edited_document() {
        let mut app = prompt_app(|request| {
            assert_actions(request, "Save", "Don't Save");
            MessageDialogResult::Custom("Cancel".into())
        });
        app.host.editor_state_mut().mark_document_changed();
        let original = app.live_document_identity();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../op-editor-core/assets/scene_templates/coffee-order-app.op");
        assert!(path.is_file());
        app.bind_tracked_file(path.to_string_lossy().into_owned(), true);
        assert!(app.reload_prompt_is_pending());
        app.poll_file_dialog();
        assert!(!app.file_dialogs.is_pending());
        assert_eq!(app.live_document_identity(), original);
        assert!(app.document_is_dirty());
    }

    #[test]
    fn figma_prompt_keep_both_requests_a_numbered_copy() {
        let mut app = prompt_app(|request| {
            assert_actions(request, "Replace", "Keep Both");
            MessageDialogResult::Custom("Keep Both".into())
        });
        app.host.editor_state_mut().mark_document_changed();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../op-editor-core/assets/scene_templates/coffee-order-app.fig");
        assert!(path.with_extension("op").is_file());
        app.begin_figma_import(path);
        assert!(matches!(
            app.file_dialogs.active_purpose(),
            Some(DialogPurpose::FigmaOverwrite { .. })
        ));
        app.poll_file_dialog();
        assert_eq!(
            app.file_dialogs.pending_figma_output,
            Some(crate::figma_import_session::ImportOutputMode::NumberedCopy)
        );
        assert!(matches!(
            app.file_dialogs.active_purpose(),
            Some(DialogPurpose::ConfirmReplace { .. })
        ));
    }

    #[test]
    fn upgrade_prompt_numbered_copy_selects_a_separate_file() {
        use crate::legacy_op_upgrade::{
            start_upgrade_prompt_with_locale, upgrade_decision_from_choice, UpgradeDecision,
        };
        let mut app = prompt_app(|request| {
            assert_actions(request, "Replace", "Numbered Copy");
            MessageDialogResult::Custom("Numbered Copy".into())
        });
        app.bind_dialog_context();
        assert!(start_upgrade_prompt_with_locale(
            op_editor_core::Locale::EnUs,
            std::path::Path::new("Old.op")
        ));
        let Some((DialogPurpose::LegacyUpgrade, crate::file_dialog::DialogResult::Message(choice))) =
            app.file_dialogs.poll()
        else {
            panic!("expected a legacy upgrade reply");
        };
        assert_eq!(
            upgrade_decision_from_choice(choice),
            UpgradeDecision::NumberedCopy
        );
    }

    #[test]
    fn update_prompt_offers_only_yes_and_no() {
        let mut app = prompt_app(|request| {
            assert!(matches!(request.level, MessageLevel::Info));
            assert!(matches!(request.rfd_buttons(), rfd::MessageButtons::YesNo));
            MessageDialogResult::No
        });
        app.host.editor_state_mut().editor_ui.update_status =
            op_editor_core::UpdateStatus::Available {
                version: "9.9.9".into(),
            };
        assert!(app.poll_update_probe());
        assert!(matches!(
            app.file_dialogs.poll(),
            Some((
                DialogPurpose::UpdateAvailable { .. },
                crate::file_dialog::DialogResult::Message(Some(Choice::No))
            ))
        ));
    }

    #[test]
    fn a_failed_zenity_is_a_backend_failure_not_an_answer() {
        assert_eq!(choice_from_zenity_question(5, "", true), None);
        assert_eq!(choice_from_zenity_question(127, "", true), None);
        assert_eq!(choice_from_zenity_question(-1, "", false), None);
    }

    #[test]
    fn alert_display_accepts_ok_and_dismiss_codes_only() {
        assert!(alert_was_displayed(0));
        assert!(alert_was_displayed(1));
        assert!(!alert_was_displayed(2));
        assert!(!alert_was_displayed(127));
        assert!(!alert_was_displayed(-1));
    }
}

#[cfg(test)]
#[path = "async_dialog_regression_tests.rs"]
mod async_dialog_regression_tests;
