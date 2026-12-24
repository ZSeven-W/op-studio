//! Shared drawing controls for the desktop and browser hosts.
use super::{
    host_canvas_geometry as canvas, host_scene_home_flow::HostInteractionSurface, PaintCx,
};
use crate::{Point2D as P, Rect};
use op_editor_core::cad_2d::{CadTool, Edit, Point};
use op_editor_core::{EditorState, Tool};

mod annotations;
use super::cad_chrome as chrome;
mod files;
mod layers;
mod part;
mod preview;
pub(super) use annotations::paint_annotations;
pub use files::import_dxf;
use op_editor_core::cad_2d::DimensionKind as Dim;
mod paint;
pub(super) use paint::paint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Tool(CadTool),
    Snap,
    Ortho,
    Chain,
    Menu,
    Grid,
    Layers,
    Files,
    Part,
    Preview,
    Fit,
    Exit,
}

const ITEMS: [(Button, &str, &str); 16] = [
    (
        Button::Tool(CadTool::Select),
        "toolbar.select",
        "M5 3l14 9-7 1-3 7Z",
    ),
    (
        Button::Tool(CadTool::Line),
        "shapes.line",
        "M4 17h4v4H4zM16 3h4v4h-4zM8 17L16 7",
    ),
    (
        Button::Tool(CadTool::Rectangle),
        "shapes.rectangle",
        "M3 5h18v14H3z",
    ),
    (
        Button::Tool(CadTool::Circle),
        "cad.circle",
        "M12 3a9 9 0 1 1 0 18 9 9 0 1 1 0-18M10 12h4M12 10v4",
    ),
    (
        Button::Tool(CadTool::Arc),
        "cad.arc",
        "M3 18a9 9 0 0 1 18 0M2 17h3v3H2zM19 17h3v3h-3zM10 7h4v4h-4z",
    ),
    (
        Button::Tool(CadTool::Polyline),
        "cad.polyline",
        "M3 18l5-12 8 12 5-12M2 16h3v3H2zM7 5h3v3H7zM14 16h3v3h-3zM19 5h3v3h-3z",
    ),
    (
        Button::Snap,
        "cad.snap",
        "M4 4h5v10a3 3 0 0 0 6 0V4h5v10a8 8 0 0 1-16 0zM4 9h5m6 0h5",
    ),
    (Button::Ortho, "cad.ortho", "M5 3v16h16M5 13h6v6"),
    (
        Button::Chain,
        "cad.chain",
        "M8 13l5-5a4 4 0 0 1 6 6l-3 3M16 11l-5 5a4 4 0 0 1-6-6l3-3",
    ),
    (
        Button::Menu,
        "menu.edit",
        "M3 5h18M3 12h18M3 19h18M8 3v4M16 10v4M11 17v4",
    ),
    (Button::Files, "cad.files", chrome::FOLDER),
    (Button::Layers, "layers.title", chrome::LAYERS),
    (Button::Part, "cad.part", chrome::PART),
    (Button::Preview, "cad.preview3d", chrome::CUBE),
    (
        Button::Fit,
        "statusbar.focusContent",
        "M3 9V4h5M16 4h5v5M21 15v5h-5M8 20H3v-5M8 9h8v6H8z",
    ),
    (Button::Exit, "common.close", chrome::CLOSE),
];

const COMMANDS: &[(Button, &str, &str)] = &[
    (Button::Tool(CadTool::Modify(Edit::Move)), "stage.move", "M"),
    (Button::Tool(CadTool::Modify(Edit::Copy)), "menu.copy", "D"),
    (
        Button::Tool(CadTool::Modify(Edit::Rotate)),
        "stage.rotate",
        "Q",
    ),
    (
        Button::Tool(CadTool::Modify(Edit::Mirror)),
        "cad.mirror",
        "I",
    ),
    (
        Button::Tool(CadTool::Modify(Edit::Offset)),
        "cad.offset",
        "O",
    ),
    (Button::Tool(CadTool::Modify(Edit::Trim)), "cad.trim", "T"),
    (
        Button::Tool(CadTool::Modify(Edit::Extend)),
        "cad.extend",
        "E",
    ),
    (
        Button::Tool(CadTool::Modify(Edit::Fillet)),
        "cad.fillet",
        "F",
    ),
    (
        Button::Tool(CadTool::Modify(Edit::Chamfer)),
        "cad.chamfer",
        "H",
    ),
    (Button::Tool(CadTool::Text), "toolbar.text", "N"),
    (Button::Tool(CadTool::Fill), "fill.title", "U"),
    (Button::Tool(CadTool::Block), "cad.block", "B"),
    (Button::Tool(CadTool::InsertBlock), "cad.insertBlock", "J"),
    (Button::Tool(CadTool::Explode), "cad.explode", "X"),
    (
        Button::Tool(CadTool::Dimension(Dim::Horizontal)),
        "cad.horizontal",
        "S",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Vertical)),
        "cad.vertical",
        "K",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Aligned)),
        "cad.aligned",
        "W",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Angular)),
        "cad.angular",
        "Z",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Radius)),
        "cad.radial",
        "[",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Diameter)),
        "cad.diameter",
        "]",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Distance)),
        "cad.measure",
        "=",
    ),
    (
        Button::Tool(CadTool::Dimension(Dim::Inspect)),
        "cad.inspect",
        "/",
    ),
    (Button::Grid, "cad.grid", "G"),
    (Button::Layers, "layers.title", "Y"),
    (Button::Files, "cad.files", "F2"),
    (Button::Part, "cad.part", "F4"),
    (Button::Preview, "cad.preview3d", "F6"),
];

fn active(state: &EditorState) -> bool {
    let ui = &state.editor_ui;
    state.cad.is_some()
        && state.tool == Tool::Select
        && state.ui.text_editing.is_none()
        && !state.stage_active()
        && !ui.preview.mode
        && !ui.workspace.visible
        && !ui.home.visible
        && !ui.comments.mode
        && !ui.works_reader_visible()
}

struct Panel {
    rect: Rect,
    step: f32,
    title: f32,
    columns: usize,
    gap: f32,
}

impl Panel {
    fn layout(full: Rect) -> Self {
        let w = (full.size.x - 80.).clamp(1., 656.);
        let title = if w >= 600. { 64. } else { 0. };
        let left = full.origin.x + 64. + ((full.size.x - 80. - w) * 0.5).max(0.);
        let columns = if w < ITEMS.len() as f32 * 29. + 12. {
            ITEMS.len().div_ceil(2)
        } else {
            ITEMS.len()
        };
        let gap = if w >= 524. { 12. } else { 0. };
        let rect = Rect::xywh(
            left,
            full.origin.y + 12.,
            w,
            if columns == ITEMS.len() { 74. } else { 110. },
        );
        Self {
            rect,
            title,
            columns,
            gap,
            step: (w - title - 12. - 3. * gap).max(1.) / columns as f32,
        }
    }
    fn button(&self, i: usize) -> Rect {
        let pos = self.rect.origin
            + P::new(
                6. + self.title
                    + (i % self.columns) as f32 * self.step
                    + self.gap * self.breaks_before(i) as f32,
                6. + (i / self.columns) as f32 * 36.,
            );
        Rect::xywh(pos.x + 1., pos.y, (self.step - 2.).max(1.), 32.)
    }
    fn breaks_before(&self, i: usize) -> usize {
        [6, 10, 15].into_iter().filter(|&b| i >= b).count()
    }
    fn popover(&self) -> Rect {
        let r = self.rect;
        let h = COMMANDS.len().div_ceil(2) as f32 * 33. + 12.;
        let w = r.size.x.min(488.);
        Rect::xywh(
            r.origin.x + (r.size.x - w) * 0.5,
            r.origin.y + r.size.y + 6.,
            w,
            h,
        )
    }
    fn item(&self, i: usize) -> Rect {
        let r = self.popover();
        // Editing and drawing on the left, dimensions and view controls on the right.
        let rows = COMMANDS.len().div_ceil(2);
        let w = (r.size.x - 12.) * 0.5;
        Rect::xywh(
            r.origin.x + 8. + (i / rows) as f32 * w,
            r.origin.y + 6. + (i % rows) as f32 * 33.,
            w - 4.,
            32.,
        )
    }
    fn hit(&self, p: P) -> Option<usize> {
        (0..ITEMS.len()).find(|i| self.button(*i).contains(p))
    }
}

pub(super) fn hint_at(
    full: Rect,
    p: P,
    cad: &op_editor_core::cad_2d::CadSession,
) -> Option<(&'static str, Rect, Option<&'static str>)> {
    let panel = Panel::layout(full);
    if let Some(i) = panel.hit(p) {
        let (button, key, _) = ITEMS[i];
        let shortcut = match button {
            Button::Tool(CadTool::Select) => Some("V"),
            Button::Tool(CadTool::Line) => Some("L"),
            Button::Tool(CadTool::Rectangle) => Some("R"),
            Button::Tool(CadTool::Circle) => Some("C"),
            Button::Tool(CadTool::Arc) => Some("A"),
            Button::Tool(CadTool::Polyline) => Some("P"),
            Button::Snap => Some("F3"),
            Button::Ortho => Some("F8"),
            _ => COMMANDS
                .iter()
                .find(|(b, _, _)| *b == button)
                .map(|(_, _, s)| *s),
        };
        return Some((key, panel.button(i), shortcut));
    }
    if cad.output.open || cad.layer_page.is_some() || cad.menu {
        return None;
    }
    preview::hint_at(full, cad, p).or_else(|| part::hint_at(full, cad, p))
}

pub fn drawing_cursor(state: &EditorState, p: P, w: f32, h: f32) -> bool {
    if !active(state) || state.cad.as_ref().is_none_or(|c| c.tool == CadTool::Select) {
        return false;
    }
    let full = canvas::canvas_rect(state, w, h);
    full.contains(p)
        && !state.cad.as_ref().is_some_and(|s| {
            s.menu || s.output.open || s.layer_page.is_some() || preview::contains(full, s, p)
        })
        && !Panel::layout(full).rect.contains(p)
        && !canvas::toolbar_rect_for(state).contains(p)
        && !canvas::status_bar_rect(state, w, h).is_some_and(|r| r.contains(p))
}

pub(super) fn track(state: &mut EditorState, p: P, viewport: P, blocked: bool) -> bool {
    let canvas = canvas::canvas_rect(state, viewport.x, viewport.y);
    let inside = !blocked
        && active(state)
        && canvas.contains(p)
        && !canvas::toolbar_rect_for(state).contains(p)
        && !canvas::status_bar_rect(state, viewport.x, viewport.y).is_some_and(|r| r.contains(p));
    let Some(cad) = &mut state.cad else {
        return false;
    };
    let next = inside.then_some(p.to_array());
    let changed = next != cad.pointer;
    cad.pointer = next;
    changed
}

fn pointer(state: &EditorState, full: Rect) -> Option<Point> {
    let cad = state.cad.as_ref()?;
    if cad.menu || cad.layer_page.is_some() || cad.output.open {
        return None;
    }
    let p = P::from_array(cad.pointer?);
    (full.contains(p) && !Panel::layout(full).rect.contains(p) && !preview::contains(full, cad, p))
        .then(|| canvas::canvas_doc_point_unclamped(state, p.x, p.y).as_dvec2())
}

fn fit(state: &mut EditorState, full: Rect) {
    let Some(board) = state.cad.as_ref().and_then(|s| s.board(state)) else {
        return;
    };
    let padding = if full.size.y >= 420. && full.size.x >= 420. {
        40.
    } else {
        8.
    };
    let offset = Panel::layout(full).rect.size.y + 14.;
    state.viewport.fit_to(
        Rect {
            origin: board.at.as_vec2(),
            size: board.size.as_vec2(),
        },
        (full.size.x - 60.).max(1.),
        (full.size.y - offset - 28.).max(1.),
        padding,
    );
    state.viewport.pan_x += 60.;
    state.viewport.pan_y += offset;
}

pub(super) fn toggle(host: &mut (impl HostInteractionSurface + ?Sized)) {
    let (_, _, w, h) = host.ix_flags();
    let state = host.host_editor_state_mut();
    if state.cad.take().is_none() {
        op_editor_core::host_keyboard_transitions::set_active_tool(state, Tool::Select);
        state.chat.focused = false;
        state.cad_start();
        let full = canvas::canvas_rect(state, w, h);
        fit(state, full);
    }
    host.host_mark_dirty();
}

fn activate(state: &mut EditorState, action: Button, full: Rect) {
    let Some(cad) = &mut state.cad else { return };
    match action {
        Button::Tool(tool) => {
            cad.set_tool(tool);
            state.clear_selection();
        }
        Button::Menu => {
            cad.part.open = false;
            cad.output.open = false;
            cad.menu = !cad.menu;
            cad.layer_page = None;
        }
        Button::Files => {
            let open = !cad.output.open || cad.output.report_page.is_some();
            cad.cancel();
            cad.output.open = open;
        }
        Button::Layers => {
            let open = cad.layer_page.is_none();
            cad.cancel();
            cad.layer_page = open.then_some(0);
        }
        Button::Grid => {
            cad.grid = !cad.grid;
            cad.menu = false;
        }
        Button::Part => {
            state.cad_part_input(None, op_editor_core::cad_2d::PartInput::Open, 0);
        }
        Button::Preview => {
            cad.menu = false;
            cad.layer_page = None;
            cad.output.open = false;
            cad.output.report_page = None;
            cad.view.open = !cad.view.open;
        }
        Button::Snap => cad.snapping = !cad.snapping,
        Button::Ortho => cad.ortho = !cad.ortho,
        Button::Chain => cad.chain = !cad.chain,
        Button::Exit => state.cad = None,
        Button::Fit => fit(state, full),
    }
}

fn confirm(host: &mut impl HostInteractionSurface, doc: Option<Point>) {
    let now = host.host_now_ms();
    let (state, ids, _, _) = host.ix_alloc_fields_mut();
    state.cad_confirm(ids, doc, now);
}

pub(super) fn press(host: &mut impl HostInteractionSurface, p: P, full: Rect) -> bool {
    let state = host.host_editor_state_mut();
    if !active(state) || !full.contains(p) {
        return false;
    }
    let panel = Panel::layout(full);
    if let Some(i) = panel.hit(p) {
        activate(state, ITEMS[i].0, full);
    } else if let Some(cad) = state.cad.as_mut().filter(|s| s.output.open) {
        files::click(cad, &panel, p);
    } else if state.cad.as_ref().is_some_and(|s| s.layer_page.is_some()) {
        layers::click(host, &panel, p);
    } else if state.cad.as_ref().is_some_and(|s| s.menu) {
        if let Some((action, _, _)) = COMMANDS
            .iter()
            .enumerate()
            .find_map(|(i, item)| panel.item(i).contains(p).then_some(*item))
        {
            activate(state, action, full)
        } else if let Some(cad) = &mut state.cad {
            cad.menu = false
        }
    } else if !panel.rect.contains(p) && preview::click(state, full, p) {
        host.host_mark_dirty();
        return true;
    } else if state.cad.as_ref().is_some_and(|c| c.part.open) && !panel.rect.contains(p) {
        part::click(host, full, p);
    } else if !panel.rect.contains(p) {
        if let Some(cad) = &mut state.cad {
            cad.pointer = Some(p.to_array());
        }
        let doc = canvas::canvas_doc_point_unclamped(state, p.x, p.y).as_dvec2();
        confirm(host, Some(doc));
    }
    host.host_mark_dirty();
    true
}

/// Called before single-letter design shortcuts. The host owns modifier
/// shortcuts, text fields, IME composition, Space-pan, and document history.
pub fn key(host: &mut impl HostInteractionSurface, key: &str) -> bool {
    let (_, _, w, h) = host.ix_flags();
    let state = host.host_editor_state_mut();
    let ui = &state.editor_ui;
    if !active(state)
        || state.navigation_open()
        || ui.file_menu_open
        || ui.import_menu_open
        || ui.layer_context_menu.is_some()
        || ui.save_name_dialog.open
        || ui.agent_settings_open
        || ui.login_modal_open
        || ui.export_dialog_open
        || ui.shape_picker.open
        || ui.missing_fonts_modal_open
        || ui.icon_picker.open
        || ui.locale_picker.open
        || ui.collab.panel.open
        || ui.account_menu_open
        || ui.prompt_center.open
    {
        return false;
    }
    let full = canvas::canvas_rect(state, w, h);
    if part::key(host, key) {
        return true;
    }
    let state = host.host_editor_state_mut();
    let Some(cad) = &mut state.cad else {
        return false;
    };
    if cad.output.open && cad.output.report_page.is_some() && key != "F2" {
        files::report_key(cad, &Panel::layout(full), key);
        host.host_mark_dirty();
        return true;
    }
    if let Some((action, _, _)) = COMMANDS
        .iter()
        .find(|(_, _, s)| s.eq_ignore_ascii_case(key))
    {
        activate(state, *action, full);
        host.host_mark_dirty();
        return true;
    }
    match key {
        "Escape" if cad.layer_page.is_some() => cad.layer_page = None,
        _ if cad.layer_page.is_some() => return true,
        "Escape" if cad.output.open || cad.output.notice.is_some() => {
            cad.output.open = false;
            cad.output.notice = None;
        }
        _ if cad.output.open => return true,
        "Escape" if cad.menu => cad.menu = false,
        "Escape"
            if cad.measurement_readout().is_some()
                || cad.edit_count() > 0
                || cad.anchor.is_some()
                || !cad.input.is_empty()
                || cad.error.is_some() =>
        {
            cad.cancel()
        }
        "Escape" => state.cad = None,
        "Enter" if cad.tool != CadTool::Select => {
            let point =
                if cad.tool == CadTool::Polyline && cad.input.is_empty() && cad.vertices.len() >= 2
                {
                    None
                } else {
                    pointer(state, full)
                };
            confirm(host, point);
        }
        "Delete" | "Backspace" if cad.tool != CadTool::Select => {
            if cad.input.pop().is_none() && !cad.vertices.is_empty() {
                cad.vertices.pop();
                cad.anchor = cad.vertices.last().copied();
            }
            cad.error = None;
        }
        "a" | "A" => activate(state, Button::Tool(CadTool::Arc), full),
        "p" | "P" => activate(state, Button::Tool(CadTool::Polyline), full),
        "l" | "L" => activate(state, Button::Tool(CadTool::Line), full),
        "c" | "C" => activate(state, Button::Tool(CadTool::Circle), full),
        "r" | "R" => activate(state, Button::Tool(CadTool::Rectangle), full),
        "v" | "V" => activate(state, Button::Tool(CadTool::Select), full),
        "F8" => activate(state, Button::Ortho, full),
        "F3" => activate(state, Button::Snap, full),
        _ => {
            let mut chars = key.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return false;
            };
            if !cad.type_char(c) {
                return false;
            }
        }
    }
    host.host_mark_dirty();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_editor_core::cad_2d::CadSession;

    #[test]
    fn toolbar_wrap_keeps_every_button_and_shortcut_reachable() {
        let cad = CadSession::new(&EditorState::starter());
        for width in [360., 540., 568., 680., 1200.] {
            let full = Rect::xywh(240., 40., width, 860.);
            let panel = Panel::layout(full);
            for (i, (button, key, _)) in ITEMS.iter().enumerate() {
                let r = panel.button(i);
                let center = r.origin + r.size * 0.5;
                assert!(panel.rect.contains(center));
                assert_eq!(panel.hit(center), Some(i));
                let (title, _, shortcut) = hint_at(full, center, &cad).unwrap();
                assert_eq!(*key, title);
                if matches!(
                    button,
                    Button::Files | Button::Layers | Button::Part | Button::Preview
                ) {
                    assert!(shortcut.is_some());
                }
            }
            for i in 0..COMMANDS.len() {
                let item = panel.item(i);
                let p = item.origin + item.size * 0.5;
                assert!(panel.popover().contains(p));
                assert_eq!(
                    (0..COMMANDS.len())
                        .filter(|&j| panel.item(j).contains(p))
                        .count(),
                    1
                );
            }
        }
    }
}
