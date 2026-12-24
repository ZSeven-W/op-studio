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
    if let Some(r) = state.cad.as_mut().and_then(|s| s.output.report.as_mut()) {
        for detail in &mut r.details {
            detail.text = localize(&detail.text, |key| translate(&state.editor_ui, key));
        }
    }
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
fn area(panel: &Panel, report: bool) -> Rect {
    let mut r = panel.popover();
    r.size.y = if report { 6. } else { 5. } * 38. + 12.;
    r
}
fn cell(panel: &Panel, i: usize) -> Rect {
    let r = area(panel, false);
    let w = (r.size.x - 12.) / 2.;
    Rect::xywh(
        r.origin.x + 7. + w * (i % 2) as f32,
        r.origin.y + 7. + 38. * (i / 2) as f32,
        w - 2.,
        36.,
    )
}
pub(super) fn click(cad: &mut CadSession, panel: &Panel, p: P) {
    if cad.output.report_page.is_some() {
        report_click(cad, panel, p);
        return;
    }
    if cad.output.report.is_some() && report_button(panel).contains(p) {
        cad.output.report_page = Some(0);
        return;
    }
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
    if let (Some(page), Some(report)) = (cad.output.report_page, &cad.output.report) {
        paint_report(cx, state, t, panel, report, page);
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
    let r = area(panel, cad.output.report.is_some());
    cx.backend.fill_round_rect(r, 10., t.popover);
    cx.backend.stroke_round_rect(r, 10., t.border, 1.);
    if cad.output.report.is_some() {
        let b = report_button(panel);
        cx.backend.stroke_round_rect(b, 6., t.border, 1.);
        label(
            cx,
            b.origin + b.size * 0.5,
            b.size.x - 8.,
            tr("cad.importReport"),
            t.primary,
        );
    }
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

use op_editor_core::cad_2d::exchange::ImportReport;

fn report_button(panel: &Panel) -> Rect {
    let mut b = cell(panel, 10);
    b.size.x = panel.rect.size.x - 14.;
    b
}

const ROWS: usize = 8;
const BOTTOM: f32 = 254.;
fn controls(panel: &Panel, index: usize) -> Rect {
    let r = panel.popover();
    let width = (r.size.x - 16.) / 4.;
    Rect::xywh(
        r.origin.x + 8. + index as f32 * width,
        r.origin.y + BOTTOM,
        width - 2.,
        30.,
    )
}

// Keep all diagnostics accessible at narrow canvas widths. Use the same
// conservative glyph budget for paint, keyboard and pointer pagination.
fn rows(panel: &Panel, report: &ImportReport) -> Vec<(String, bool)> {
    let width = (panel.rect.size.x - 28.).max(14.) as usize;
    let mut lines = Vec::new();
    for detail in &report.details {
        let loss = detail.loss;
        let mut row = String::new();
        let mut used = 0;
        for c in detail.text.chars() {
            let advance = match c {
                'a'..='z' if c != 'w' && c != 'm' => 9,
                '0'..='9' | ' ' | '.' | ',' => 8,
                'A'..='Z' => 12,
                _ => 14,
            };
            if used + advance > width && !row.is_empty() {
                lines.push((std::mem::take(&mut row), loss));
                used = 0;
            }
            used += advance;
            row.push(c);
        }
        lines.push((row, loss));
    }
    lines
}
pub(super) fn report_key(cad: &mut CadSession, panel: &Panel, key: &str) {
    let out = &mut cad.output;
    let (Some(page), Some(report)) = (&mut out.report_page, &out.report) else {
        return;
    };
    match key {
        "ArrowLeft" | "PageUp" => *page = page.saturating_sub(1),
        "ArrowRight" | "PageDown" => {
            *page = (*page + 1).min(rows(panel, report).len().saturating_sub(1) / ROWS)
        }
        "Escape" | "Enter" => {
            out.open = false;
            out.report_page = None;
        }
        _ => {}
    }
}
fn report_click(cad: &mut CadSession, panel: &Panel, p: P) {
    let key = match (0..4).find(|&i| controls(panel, i).contains(p)) {
        Some(0) => "ArrowLeft",
        Some(2) => "ArrowRight",
        Some(3) => "Escape",
        _ if !report_rect(panel).contains(p) => "Escape",
        _ => return,
    };
    report_key(cad, panel, key)
}
fn report_rect(panel: &Panel) -> Rect {
    let mut rect = panel.popover();
    rect.size.y = BOTTOM + 38.;
    rect
}
fn paint_report(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    t: &Theme,
    panel: &Panel,
    report: &ImportReport,
    page: usize,
) {
    let r = report_rect(panel);
    cx.backend.fill_round_rect(r, 10., t.popover);
    cx.backend.stroke_round_rect(r, 10., t.border, 1.);
    let tr = |key| translate(&state.editor_ui, key);
    let center = |y| r.origin + P::new(r.size.x * 0.5, y);
    let width = r.size.x - 20.;
    let rows = rows(panel, report);
    let pages = rows.len().div_ceil(ROWS).max(1);
    let page = page.min(pages - 1);
    if let Some([g, l, d]) = report.objects {
        label(cx, center(20.), width, tr("cad.importReport"), t.primary);
        for (i, (key, n)) in [
            ("cad.importedGeometry", g),
            ("cad.importedText", l),
            ("cad.importedDims", d),
            ("cad.skipped", report.skipped),
        ]
        .into_iter()
        .enumerate()
        {
            let pos = center(45.) + P::new((i as f32 - 1.5) * width / 4., 0.);
            let color = if i == 3 && n > 0 {
                t.destructive
            } else {
                t.foreground
            };
            label(cx, pos, width * 0.25, &format!("{} {n}", tr(key)), color);
        }
        let unit = report.source_unit_mm.unwrap_or(1.);
        label(
            cx,
            center(68.),
            width,
            &format!("1 DXF = {unit} mm"),
            t.foreground,
        );
        if rows.is_empty() {
            label(cx, center(151.), width, tr("cad.cleanImport"), t.foreground)
        }
    } else {
        label(
            cx,
            center(36.),
            width,
            tr("cad.importFailed"),
            t.destructive,
        );
    }
    for (i, (line, loss)) in rows.iter().skip(page * ROWS).take(ROWS).enumerate() {
        label(
            cx,
            center(95. + i as f32 * 20.),
            width,
            line,
            if *loss { t.destructive } else { t.foreground },
        );
    }
    let counter = format!("{} / {pages}", page + 1);
    for (i, title) in ["‹", &counter, "›", tr("common.close")].iter().enumerate() {
        let b = controls(panel, i);
        let active = match i {
            0 => page > 0,
            2 => page + 1 < pages,
            3 => true,
            _ => false,
        };
        if active {
            cx.backend.stroke_round_rect(b, 6., t.border, 1.);
        }
        label(
            cx,
            b.origin + b.size * 0.5,
            b.size.x - 4.,
            title,
            if active { t.primary } else { t.foreground },
        );
    }
}

fn localize(raw: &str, tr: impl Fn(&'static str) -> &'static str) -> String {
    let (prefix, reason) = raw
        .split_once(" × ")
        .map_or((String::new(), raw), |(n, msg)| (format!("{n} × "), msg));
    let value = match reason {
        "Expanded INSERT into editable objects" => format!("INSERT · {}", tr("cad.expanded")),
        "DIMENSION restyled in mm" => format!("DIMENSION · {}", tr("cad.dimensionStyle")),
        "DIMENSION imported as static graphics" => format!("DIMENSION · {}", tr("cad.staticDim")),
        "MTEXT inline styling flattened" => format!("MTEXT · {}", tr("cad.flattenedStyle")),
        "MTEXT layout approximated" => format!("MTEXT · {}", tr("cad.textLayout")),
        "Text alignment approximated" | "Text font or transform approximated" => {
            format!("TEXT · {}", tr("cad.textLayout"))
        }
        "No drawing units. Assumed millimeters" => tr("cad.assumedMm").to_owned(),
        "Hidden content excluded from visible exports" => tr("cad.hiddenExport").to_owned(),
        _ if reason.starts_with("Skipped ") => {
            let s = reason.trim_start_matches("Skipped ");
            let item = if let Some((obj, suffix)) = s.split_once(" (") {
                let detail = match suffix.trim_end_matches(')') {
                    "nonuniform curve scale" => tr("cad.nonUniform"),
                    "non-planar" => tr("cad.nonPlanar"),
                    "paper space" => tr("cad.paperSpace"),
                    rest => rest,
                };
                format!("{obj} · {detail}")
            } else {
                s.into()
            };
            format!("{} {item}", tr("cad.skipped"))
        }
        _ => reason.into(),
    };
    prefix + &value
}
