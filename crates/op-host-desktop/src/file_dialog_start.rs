//! Start a native file dialog for a remaining Stage D picker. The matching
//! finish path runs only from `poll_file_dialog`.

use crate::file_dialog::{DialogKind, DialogPurpose, DialogRequest};
use crate::persistence;
use op_editor_core::editor_ui_state::FileAction;
use op_host_services::doc_io::ActionOutcome;

impl crate::DesktopApp {
    pub(crate) fn start_dialog(&mut self, request: DialogRequest, purpose: DialogPurpose) -> bool {
        self.bind_dialog_context();
        self.file_dialogs
            .start(self.window.as_ref(), request, purpose)
    }

    fn picker_title(&self, key: &'static str) -> String {
        op_i18n::translate(self.host.editor_state().editor_ui.locale, key).to_string()
    }

    fn export_save_request(
        &self,
        filter_label: &str,
        filter_exts: &[&str],
        default_name: &str,
    ) -> DialogRequest {
        DialogRequest {
            kind: DialogKind::SaveFile,
            title: Some(self.picker_title("dialog.pickerExportTitle")),
            filters: vec![(
                filter_label.to_string(),
                filter_exts.iter().map(|ext| (*ext).to_string()).collect(),
            )],
            file_name: Some(default_name.to_string()),
        }
    }

    /// Returns `Some` when `action` is a Stage D picker that this host owns.
    pub(crate) fn try_start_picker_action(&mut self, action: FileAction) -> Option<ActionOutcome> {
        match action {
            FileAction::ExportGlb => {
                self.start_export_glb();
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportImageConfirm => {
                self.start_export_image();
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportMotionConfirm => {
                self.start_export_motion();
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportDeckPdfSelection => {
                self.start_export_deck_pdf();
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportAllFrames => {
                self.host
                    .editor_state_mut()
                    .editor_ui
                    .image_panel
                    .close_popovers();
                crate::persistence_export_batch::start_export_all_frames(self);
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportSlideshowHtml => {
                self.host
                    .editor_state_mut()
                    .editor_ui
                    .image_panel
                    .close_popovers();
                crate::persistence_export_html::start_export_slideshow_html(self);
                Some(ActionOutcome::Noop)
            }
            FileAction::ExportPptx => {
                self.host
                    .editor_state_mut()
                    .editor_ui
                    .image_panel
                    .close_popovers();
                crate::persistence_export_pptx::start_export_pptx(self);
                Some(ActionOutcome::Noop)
            }
            FileAction::Share => {
                self.host
                    .editor_state_mut()
                    .editor_ui
                    .image_panel
                    .close_popovers();
                crate::persistence_share::start_share(self);
                Some(ActionOutcome::Noop)
            }
            FileAction::ImportImageOrSvg => {
                if self.host.gate_collaboration_action(
                    op_editor_core::CollabGateAction::Document(
                        op_editor_core::CollabDocumentMutation::NodeBatch,
                    ),
                    op_editor_core::CollabEditSource::Import,
                ) {
                    crate::persistence_image::start_import_image_or_svg(self);
                }
                Some(ActionOutcome::Noop)
            }
            FileAction::PickFillImage => {
                if self.host.gate_collaboration_action(
                    op_editor_core::CollabGateAction::Document(
                        op_editor_core::CollabDocumentMutation::NodeBatch,
                    ),
                    op_editor_core::CollabEditSource::Import,
                ) {
                    crate::persistence_image::start_pick_fill_image(self);
                }
                Some(ActionOutcome::Noop)
            }
            FileAction::RelinkImage => {
                if self.host.gate_collaboration_action(
                    op_editor_core::CollabGateAction::Document(
                        op_editor_core::CollabDocumentMutation::NodeBatch,
                    ),
                    op_editor_core::CollabEditSource::Import,
                ) {
                    crate::persistence_image::start_relink_image(self);
                }
                Some(ActionOutcome::Noop)
            }
            _ => None,
        }
    }

    fn start_export_glb(&mut self) {
        use op_host_services::export::{self, EditorExportScope};
        let scope = EditorExportScope::Glb;
        let name = export::default_export_file_name(self.host.editor_state(), &scope);
        let request = self.export_save_request("glTF Binary", &["glb"], &name);
        let _ = self.start_dialog(request, DialogPurpose::ExportGlb);
    }

    fn start_export_image(&mut self) {
        use op_editor_core::editor_ui_state::ExportFormat as Fmt;
        let fmt = self.host.editor_state().editor_ui.export_format;
        let (filter_label, filter_exts): (&str, &[&str]) = match fmt {
            Fmt::Png => ("PNG", &["png"]),
            Fmt::Jpeg => ("JPEG", &["jpg", "jpeg"]),
            Fmt::Webp => ("WEBP", &["webp"]),
            Fmt::Svg => ("SVG", &["svg"]),
            Fmt::Pdf => ("PDF", &["pdf"]),
        };
        let default_name = persistence::export_dialog_default_name(self.host.editor_state());
        let request = self.export_save_request(filter_label, filter_exts, &default_name);
        let snapshot = crate::file_dialog::ExportImageSnapshot::capture(self.host.editor_state());
        let _ = self.start_dialog(request, DialogPurpose::ExportImage { snapshot });
    }

    fn start_export_motion(&mut self) {
        use op_host_services::export::{self, EditorExportScope};
        let Some(request) = self
            .host
            .editor_state_mut()
            .editor_ui
            .motion_export
            .pending
            .take()
        else {
            return;
        };
        let format = request.format;
        let scope = EditorExportScope::Motion(request.clone());
        let name = export::default_export_file_name(self.host.editor_state(), &scope);
        let dialog = self.export_save_request(format.label(), &[format.extension()], &name);
        let _ = self.start_dialog(dialog, DialogPurpose::ExportMotion { request });
    }

    fn start_export_deck_pdf(&mut self) {
        let request = self.export_save_request("PDF", &["pdf"], "openpencil-slides.pdf");
        let boards =
            op_editor_core::preview_slideshow::selected_page_boards(self.host.editor_state());
        let _ = self.start_dialog(request, DialogPurpose::ExportDeckPdfSelection { boards });
    }

    pub(crate) fn start_pick_file(
        &mut self,
        purpose: DialogPurpose,
        title: Option<String>,
        filters: Vec<(String, Vec<String>)>,
    ) -> bool {
        self.start_dialog(
            DialogRequest {
                kind: DialogKind::PickFile,
                title,
                filters,
                file_name: None,
            },
            purpose,
        )
    }

    pub(crate) fn start_pick_files(
        &mut self,
        purpose: DialogPurpose,
        title: Option<String>,
        filters: Vec<(String, Vec<String>)>,
    ) -> bool {
        self.start_dialog(
            DialogRequest {
                kind: DialogKind::PickFiles,
                title,
                filters,
                file_name: None,
            },
            purpose,
        )
    }

    pub(crate) fn start_pick_folder(
        &mut self,
        purpose: DialogPurpose,
        title: Option<String>,
    ) -> bool {
        self.start_dialog(
            DialogRequest {
                kind: DialogKind::PickFolder,
                title,
                filters: Vec::new(),
                file_name: None,
            },
            purpose,
        )
    }

    pub(crate) fn start_save_file(
        &mut self,
        purpose: DialogPurpose,
        title: Option<String>,
        filters: Vec<(String, Vec<String>)>,
        file_name: Option<String>,
    ) -> bool {
        self.start_dialog(
            DialogRequest {
                kind: DialogKind::SaveFile,
                title,
                filters,
                file_name,
            },
            purpose,
        )
    }
}
