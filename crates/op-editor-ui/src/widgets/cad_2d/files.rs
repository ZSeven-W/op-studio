use super::{canvas, fit, paint::label, HostInteractionSurface, PaintCx, Panel, Rect, P};
use crate::{widgets::editor_state_ext::translate, Theme};
use op_editor_core::{
    cad_2d::{exchange::FileAction, CadSession, CadTool},
    EditorState,
};

pub fn import_dxf(
    host: &mut impl HostInteractionSurface,
    src: &str,
) -> Result<Vec<String>, String> {
    let (_, _, w, h) = host.ix_flags();
    let now = host.host_now_ms();
    let (state, ids, _, _) = host.ix_alloc_fields_mut();
    let warnings = state.import_dxf(ids, src, now)?;
    let full = canvas::canvas_rect(state, w, h);
    fit(state, full);
    host.host_mark_dirty();
    Ok(warnings)
}

const SCALES: &[(f64, &str)] = &[
    (1., "1:1"),
    (0.5, "1:2"),
    (0.2, "1:5"),
    (0.1, "1:10"),
    (0.05, "1:20"),
    (0.02, "1:50"),
    (0.01, "1:100"),
    (0.005, "1:200"),
    (2., "2:1"),
    (5., "5:1"),
];
fn area(panel: &Panel) -> Rect {
    let mut r = panel.popover();
    r.size.y = 5. * 38. + 12.;
    r
}
fn cell(panel: &Panel, i: usize) -> Rect {
    let r = area(panel);
    let w = (r.size.x - 12.) / 2.;
    Rect::xywh(
        r.origin.x + 7. + w * (i % 2) as f32,
        r.origin.y + 7. + 38. * (i / 2) as f32,
        w - 2.,
        36.,
    )
}
pub(super) fn click(cad: &mut CadSession, panel: &Panel, p: P) {
    let page = &mut cad.output.page;
    let Some(index) = (0..10).find(|&i| cell(panel, i).contains(p)) else {
        cad.output.open = false;
        return;
    };
    cad.output.notice = None;
    match index {
        0 | 1 | 6 | 8 | 9 => {
            cad.output.request = Some(match index {
                0 => FileAction::Import,
                1 => FileAction::Dxf,
                8 => FileAction::Cut,
                9 => FileAction::Stl,
                _ => FileAction::Pdf(*page),
            });
            cad.output.open = false
        }
        2 => {
            let [w, h] = page.paper_mm;
            let mut sheet = if w.max(h) > 300. {
                [297., 210.]
            } else {
                [420., 297.]
            };
            if w < h {
                sheet.swap(0, 1)
            }
            page.paper_mm = sheet
        }
        3 => page.paper_mm.swap(0, 1),
        4 => {
            let current = SCALES
                .iter()
                .position(|(s, _)| *s == page.scale)
                .unwrap_or_default();
            page.scale = SCALES[(current + 1) % SCALES.len()].0;
        }
        5 if page.window.is_some() => page.window = None,
        5 => cad.set_tool(CadTool::Window),
        _ => cad.output.open = false,
    }
}

pub(super) fn paint(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    t: &Theme,
    panel: &Panel,
    cad: &CadSession,
) {
    if !cad.output.open {
        return;
    }
    let page = cad.output.page;
    let [w, h] = page.paper_mm;
    let tr = |key| translate(&state.editor_ui, key);
    let scale = SCALES
        .iter()
        .find(|(s, _)| *s == page.scale)
        .map_or("1:1", |(_, l)| l);
    let texts = [
        tr("cad.importDxf"),
        tr("cad.exportDxf"),
        if w.max(h) > 300. { "A3" } else { "A4" },
        if w > h {
            tr("cad.landscape")
        } else {
            tr("cad.portrait")
        },
        scale,
        if page.window.is_some() {
            tr("cad.clearWindow")
        } else {
            tr("cad.window")
        },
        tr("cad.exportPdf"),
        tr("common.close"),
        tr("cad.cutDxf"),
        tr("cad.partStl"),
    ];
    let r = area(panel);
    cx.backend.fill_round_rect(r, 10., t.popover);
    cx.backend.stroke_round_rect(r, 10., t.border, 1.);
    for (i, text) in texts.iter().enumerate() {
        let r = cell(panel, i);
        let action = matches!(i, 0 | 1 | 6 | 8 | 9);
        let hover = cad.pointer.is_some_and(|p| r.contains(P::from_array(p)));
        let bg = if i == 6 {
            t.primary
        } else if hover {
            t.button_hover
        } else {
            t.popover
        };
        cx.backend.fill_round_rect(r, 6., bg);
        if !action {
            cx.backend.stroke_round_rect(r, 6., t.border, 1.)
        }
        let color = if i == 6 {
            t.primary_foreground
        } else if action {
            t.primary
        } else {
            t.foreground
        };
        label(cx, r.origin + r.size * 0.5, r.size.x - 8., text, color)
    }
}
