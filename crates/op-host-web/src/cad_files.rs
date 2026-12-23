//! Browser file handoff for the shared CAD sheet.
use crate::{
    dom_io::{open_file_picker, read_file, ReadMode},
    repaint_ctx::RepaintContext,
};
use op_editor_core::cad_2d::exchange::{FileAction, Plot};
use std::{cell::RefCell, rc::Rc};

fn notice<C: RepaintContext>(inner: &Rc<RefCell<C>>, message: String) {
    let mut b = inner.borrow_mut();
    b.host_mut()
        .editor_state_mut()
        .cad_file_notice(Some(message));
    b.host_mut().mark_editor_state_dirty();
    let _ = b.repaint();
}

fn download<C: RepaintContext>(
    inner: &Rc<RefCell<C>>,
    action: FileAction,
    plot: Plot,
    font: Option<&[u8]>,
) {
    let (name, mime, data) = match action {
        FileAction::Dxf => (
            "drawing.dxf",
            "image/vnd.dxf",
            plot.dxf().map(String::into_bytes),
        ),
        FileAction::Pdf(page) => ("drawing.pdf", "application/pdf", plot.pdf(page, font)),
        _ => return,
    };
    match data {
        Ok(bytes) => {
            if crate::web_clipboard::download_bytes(name, mime, &bytes).is_err() {
                notice(inner, "Download failed".into())
            } else if let Some(message) = plot.warnings.into_iter().next() {
                notice(inner, message)
            }
        }
        Err(e) => notice(inner, e),
    }
}

pub(crate) fn drain<C: RepaintContext + 'static>(inner: &Rc<RefCell<C>>) {
    let Some(action) = inner
        .borrow_mut()
        .host_mut()
        .editor_state_mut()
        .cad_file_action()
    else {
        return;
    };
    if action == FileAction::Import {
        let inner = inner.clone();
        let rev = inner.borrow().host().editor_state().document_revision();
        open_file_picker(
            ".dxf",
            Box::new(move |file| {
                if file.size() > Plot::DXF_LIMIT as f64 {
                    notice(&inner, "DXF exceeds 32 MiB".into());
                    return;
                }
                let target = inner.clone();
                read_file(
                    file,
                    ReadMode::Text,
                    Box::new(move |value| {
                        let mut b = target.borrow_mut();
                        let state = b.host().editor_state();
                        if state.document_revision() != rev || state.cad.is_none() {
                            return;
                        }
                        let result = value
                            .as_string()
                            .ok_or_else(|| "DXF requires UTF-8".to_owned())
                            .and_then(|text| crate::widget_host::import_dxf(b.host_mut(), &text));
                        if let Err(e) = result {
                            b.host_mut().editor_state_mut().cad_file_notice(Some(e))
                        }
                        b.host_mut().mark_editor_state_dirty();
                        let _ = b.repaint();
                    }),
                );
            }),
        );
        return;
    }
    if matches!(action, FileAction::Cut | FileAction::Stl) {
        let result = inner.borrow().host().editor_state().cad_part_file(action);
        if let Err(e) = result.and_then(|file| {
            crate::web_clipboard::download_bytes(file.name, file.mime, &file.bytes)
                .map_err(|_| "Download failed".to_string())
        }) {
            notice(inner, e)
        }
        return;
    }
    let plot = inner.borrow().host().editor_state().cad_plot();
    match plot {
        Err(e) => notice(inner, e),
        Ok(plot) if matches!(action, FileAction::Pdf(_)) && plot.needs_font() => {
            let url = crate::daemon_base::daemon_url("/pkg/assets/fonts/NotoSansSC-VF.ttf");
            let inner = inner.clone();
            crate::web_asset_fetch::fetch_bytes(&url, move |result| {
                download(&inner, action, plot, result.ok().as_deref())
            });
        }
        Ok(plot) => download(inner, action, plot, None),
    }
}
