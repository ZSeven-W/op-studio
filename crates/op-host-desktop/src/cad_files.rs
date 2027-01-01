//! The desktop shell owns file dialogs. CAD import is an ordinary document edit.
use crate::file_dialog::{DialogPurpose, DialogResult};
use crate::DesktopApp;
use op_editor_core::cad_2d::exchange::{FileAction, Page, Plot};
use op_host_native::WidgetHostNative;

pub fn drain(app: &mut DesktopApp) -> bool {
    let Some(action) = app.host.editor_state_mut().cad_file_action() else {
        return false;
    };
    if action == FileAction::Import {
        if !app.host.gate_collaboration_action(
            op_editor_core::CollabGateAction::Document(
                op_editor_core::CollabDocumentMutation::NodeBatch,
            ),
            op_editor_core::CollabEditSource::Import,
        ) {
            apply_cad_result(
                &mut app.host,
                action,
                Err("DXF import requires edit access".into()),
            );
            return true;
        }
        let _ = app.start_pick_file(
            DialogPurpose::ImportCadDxf,
            None,
            vec![("DXF".to_string(), vec!["dxf".to_string()])],
        );
        app.host.mark_editor_state_dirty();
        return true;
    }
    match prepare_export(&app.host, action) {
        Ok(prepared) => {
            let _ = app.start_save_file(
                DialogPurpose::ExportCad {
                    action_debug: encode_cad_action(action),
                },
                None,
                vec![(prepared.ext.to_string(), vec![prepared.ext.to_string()])],
                Some(prepared.name),
            );
        }
        Err(e) => apply_cad_result(&mut app.host, action, Err(e)),
    }
    app.host.mark_editor_state_dirty();
    true
}

pub(crate) fn finish_import(app: &mut DesktopApp, result: DialogResult) {
    let DialogResult::Path(path) = result else {
        return;
    };
    if !app.host.gate_collaboration_action(
        op_editor_core::CollabGateAction::Document(
            op_editor_core::CollabDocumentMutation::NodeBatch,
        ),
        op_editor_core::CollabEditSource::Import,
    ) {
        apply_cad_result(
            &mut app.host,
            FileAction::Import,
            Err("DXF import requires edit access".into()),
        );
        app.host.mark_editor_state_dirty();
        return;
    }
    let outcome = import_dxf(&mut app.host, path);
    apply_cad_result(&mut app.host, FileAction::Import, outcome);
    app.host.mark_editor_state_dirty();
}

pub(crate) fn finish_export(app: &mut DesktopApp, action_debug: &str, result: DialogResult) {
    let DialogResult::Path(path) = result else {
        return;
    };
    let Some(action) = decode_cad_action(action_debug) else {
        return;
    };
    let outcome = match prepare_export(&app.host, action) {
        Ok(prepared) => {
            write_export(path, prepared.ext, prepared.bytes).map(|()| prepared.warnings)
        }
        Err(e) => Err(e),
    };
    apply_cad_result(&mut app.host, action, outcome);
    app.host.mark_editor_state_dirty();
}

fn apply_cad_result(
    host: &mut WidgetHostNative,
    action: FileAction,
    outcome: Result<Vec<String>, String>,
) {
    match outcome {
        Ok(_) if action == FileAction::Import => {}
        Err(e) if action == FileAction::Import => host.editor_state_mut().cad_import_error(e),
        Ok(warnings) => host
            .editor_state_mut()
            .cad_file_notice(warnings.into_iter().next()),
        Err(e) => host.editor_state_mut().cad_file_notice(Some(e)),
    }
}

fn import_dxf(
    host: &mut WidgetHostNative,
    path: std::path::PathBuf,
) -> Result<Vec<String>, String> {
    if path.metadata().map_err(|e| e.to_string())?.len() > Plot::DXF_LIMIT as u64 {
        return Err("DXF exceeds 32 MiB".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "DXF requires UTF-8")?;
    host.import_cad_dxf(&text)
}

struct PreparedCadExport {
    name: String,
    ext: &'static str,
    bytes: Vec<u8>,
    warnings: Vec<String>,
}

fn prepare_export(
    host: &WidgetHostNative,
    action: FileAction,
) -> Result<PreparedCadExport, String> {
    if matches!(action, FileAction::Cut | FileAction::Stl) {
        let file = host.editor_state().cad_part_file(action)?;
        return Ok(PreparedCadExport {
            name: file.name.to_string(),
            ext: file.extension,
            bytes: file.bytes,
            warnings: Vec::new(),
        });
    }
    let plot = host.editor_state().cad_plot()?;
    let (ext, bytes) = match action {
        FileAction::Pdf(page) => (
            "pdf",
            plot.pdf(
                page,
                Some(include_bytes!(
                    "../../../packaging/shared/fonts/NotoSansSC-VF.ttf"
                )),
            )?,
        ),
        FileAction::Dxf => ("dxf", plot.dxf()?.into_bytes()),
        _ => unreachable!(),
    };
    Ok(PreparedCadExport {
        name: format!("drawing.{ext}"),
        ext,
        bytes,
        warnings: plot.warnings,
    })
}

fn write_export(path: std::path::PathBuf, ext: &str, bytes: Vec<u8>) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Expected .{ext} extension"));
    }
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(())
}

fn encode_cad_action(action: FileAction) -> String {
    match action {
        FileAction::Import => "Import".into(),
        FileAction::Dxf => "Dxf".into(),
        FileAction::Cut => "Cut".into(),
        FileAction::Stl => "Stl".into(),
        FileAction::Pdf(page) => {
            let window = match page.window {
                Some([a, b]) => format!("{},{},{},{}", a.x, a.y, b.x, b.y),
                None => String::new(),
            };
            format!(
                "Pdf;{};{};{};{};{window}",
                page.paper_mm[0], page.paper_mm[1], page.margin_mm, page.scale
            )
        }
    }
}

fn decode_cad_action(debug: &str) -> Option<FileAction> {
    match debug {
        "Import" => Some(FileAction::Import),
        "Dxf" => Some(FileAction::Dxf),
        "Cut" => Some(FileAction::Cut),
        "Stl" => Some(FileAction::Stl),
        other => {
            let rest = other.strip_prefix("Pdf;")?;
            let mut parts = rest.splitn(5, ';');
            let paper_w = parts.next()?.parse().ok()?;
            let paper_h = parts.next()?.parse().ok()?;
            let margin_mm = parts.next()?.parse().ok()?;
            let scale = parts.next()?.parse().ok()?;
            let window = match parts.next().unwrap_or("") {
                "" => None,
                coords => {
                    let mut nums = coords.split(',');
                    let x1 = nums.next()?.parse().ok()?;
                    let y1 = nums.next()?.parse().ok()?;
                    let x2 = nums.next()?.parse().ok()?;
                    let y2 = nums.next()?.parse().ok()?;
                    Some([
                        op_editor_core::cad_2d::Point::new(x1, y1),
                        op_editor_core::cad_2d::Point::new(x2, y2),
                    ])
                }
            };
            Some(FileAction::Pdf(Page {
                paper_mm: [paper_w, paper_h],
                margin_mm,
                scale,
                window,
            }))
        }
    }
}
