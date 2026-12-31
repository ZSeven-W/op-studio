//! The painted window controls (close / minimise / maximise) — geometry,
//! hit-test and paint, shared by the canvas `TopBar` and by the taller
//! headers of Home and the workspace. Split out of `top_bar.rs` to keep
//! that file under the repo's 800-line cap (same rationale as the
//! `top_bar_paint` sibling).

use crate::widgets::home_surface::{layout::TOPBAR_PAD_X, HomeLayout, HOME_TOPBAR_H};
use crate::widgets::host_canvas_geometry::{immersive_preview, workspace_docked};
use crate::widgets::top_bar::*;
use crate::widgets::workspace_surface::{WorkspaceLayout, BACK_INSET, HEADER_RIGHT_INSET};
use crate::widgets::PaintCx;
use crate::{Color, Point2D, Rect};
use jian_ui::Styled;
use op_editor_core::{
    EditorState, EditorUiState, WindowControlRequest, WindowControlStyle, WindowControls,
    WORKSPACE_HEADER_H,
};

/// Windows caption-button width.
const CAPTION_W: f32 = 46.0;
/// GNOME header-bar button: cell width and round-plate diameter.
const GNOME_STEP: f32 = 34.0;
const GNOME_PLATE: f32 = 24.0;
/// Gap from the window edge to the first GNOME cell.
const GNOME_MARGIN: f32 = 4.0;
/// Gap between the cluster and the app's own chrome.
const CLUSTER_GAP: f32 = 8.0;

/// `(margin from the window edge, cell width)` of a control cluster.
fn cluster_metrics(style: WindowControlStyle) -> (f32, f32) {
    match style {
        // Square slop around each dot: adjacent cells tile without overlap.
        WindowControlStyle::Dots => (PAD + (TRAFFIC_DOT - TRAFFIC_STEP) / 2.0, TRAFFIC_STEP),
        WindowControlStyle::Caption => (0.0, CAPTION_W),
        WindowControlStyle::Gnome => (GNOME_MARGIN, GNOME_STEP),
    }
}

/// Room a cluster of `count` controls keeps clear, measured from the window
/// edge to where the app's own chrome may start.
fn cluster_span(style: WindowControlStyle, count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    if style == WindowControlStyle::Dots {
        return PAD + TRAFFIC_CLUSTER_W;
    }
    let (margin, step) = cluster_metrics(style);
    margin + step * count as f32 + CLUSTER_GAP
}

/// Every painted control with its full-height hit cell in `bar`.
fn control_cells(
    controls: &WindowControls,
    bar: Rect,
) -> impl Iterator<Item = (WindowControlRequest, Rect)> + '_ {
    let (margin, step) = cluster_metrics(controls.style);
    let left = bar.origin.x + margin;
    let right = bar.origin.x + bar.size.x - margin - step * controls.right.len() as f32;
    // macOS keeps its native traffic lights, so the dots never paint there.
    let native = cfg!(target_os = "macos") && controls.style == WindowControlStyle::Dots;
    [(left, &controls.left), (right, &controls.right)]
        .into_iter()
        .filter(move |_| !native)
        .flat_map(move |(x, side)| {
            side.iter().enumerate().map(move |(i, control)| {
                let cell = Rect::xywh(x + step * i as f32, bar.origin.y, step, bar.size.y);
                (*control, cell)
            })
        })
}

fn control_at(
    controls: &WindowControls,
    bar: Rect,
    point: Point2D,
) -> Option<WindowControlRequest> {
    control_cells(controls, bar).find_map(|(control, cell)| cell.contains(point).then_some(control))
}

/// The header strip the window controls sit on: the TopBar, or the taller
/// header of the surface that replaces it.
pub fn window_control_bar(state: &EditorState, viewport_w: f32) -> Rect {
    let height = if state.editor_ui.home.visible {
        HOME_TOPBAR_H
    } else if workspace_docked(state) && !immersive_preview(state) {
        WORKSPACE_HEADER_H
    } else {
        TOP_BAR_HEIGHT
    };
    Rect::xywh(0.0, 0.0, viewport_w, height)
}

/// The window control under `point` on whichever header is showing.
pub fn window_control_at(
    state: &EditorState,
    viewport_w: f32,
    point: Point2D,
) -> Option<WindowControlRequest> {
    if state.editor_ui.touch_chrome() {
        return None;
    }
    let bar = window_control_bar(state, viewport_w);
    control_at(&state.editor_ui.window_controls, bar, point)
}

impl TopBar {
    /// Left-edge reservation for the window controls. Collapses to
    /// `0` in fullscreen on macOS — the native traffic lights hide
    /// then, so the gap would be dead space.
    pub(super) fn left_inset(&self) -> f32 {
        if !self.show_traffic_controls || (self.fullscreen && cfg!(target_os = "macos")) {
            return 0.0;
        }
        let controls = &self.window_controls;
        (cluster_span(controls.style, controls.left.len()) - PAD).max(0.0)
    }

    /// The x the right cluster lays out against, `PAD` included: the bar's
    /// right edge, less any window controls there.
    pub(super) fn right_edge(&self, rect: Rect) -> f32 {
        let right = rect.origin.x + rect.size.x;
        if !self.show_traffic_controls {
            return right;
        }
        let controls = &self.window_controls;
        right - (cluster_span(controls.style, controls.right.len()) - PAD).max(0.0)
    }

    /// Resolve a press on the window controls. `None` for a press
    /// anywhere else (including the app's own buttons). The desktop
    /// runner consults this before its normal TopBar hit-test so the
    /// click drives the window, not the app.
    pub fn window_control_at(&self, rect: Rect, point: Point2D) -> Option<WindowControlRequest> {
        if !self.show_traffic_controls {
            return None;
        }
        control_at(&self.window_controls, rect, point)
    }
}

/// Room the window controls take at the `(left, right)` edges of Home's and
/// the workspace's header. The dots, like the native macOS traffic lights,
/// own the first [`BACK_INSET`] px.
pub(super) fn header_control_spans(ui: &EditorUiState) -> (f32, f32) {
    let controls = &ui.window_controls;
    if controls.style == WindowControlStyle::Dots {
        return (BACK_INSET, 0.0);
    }
    (
        cluster_span(controls.style, controls.left.len()),
        cluster_span(controls.style, controls.right.len()),
    )
}

/// How far Home's right-hand buttons move left to clear the window controls.
pub(super) fn home_control_shift(ui: &EditorUiState) -> f32 {
    (header_control_spans(ui).1 - TOPBAR_PAD_X).max(0.0)
}

/// Clear the window controls on Home's top bar.
pub(super) fn adapt_home_layout(layout: &mut HomeLayout, ui: &EditorUiState) {
    let shift = home_control_shift(ui);
    for rect in [
        &mut layout.language,
        &mut layout.professional,
        &mut layout.open_file,
        &mut layout.account,
    ] {
        rect.origin.x -= shift;
    }
}

/// Clear the window controls on the workspace header, whose stock layout
/// starts after the dots.
pub(super) fn adapt_workspace_layout(layout: &mut WorkspaceLayout, ui: &EditorUiState) {
    let (left, right) = header_control_spans(ui);
    for rect in [&mut layout.back, &mut layout.doc_tile, &mut layout.title] {
        rect.origin.x -= BACK_INSET - left.max(HEADER_RIGHT_INSET);
    }
    for rect in [&mut layout.export, &mut layout.professional] {
        rect.origin.x -= (right - HEADER_RIGHT_INSET).max(0.0);
    }
}

/// Paint the window controls on Home's or the workspace's header.
pub(super) fn paint_header_window_controls(
    cx: &mut PaintCx<'_>,
    ui: &EditorUiState,
    bar: Rect,
    ink: Color,
) {
    if !ui.touch_chrome() {
        let (hover, maximized) = (ui.topbar_traffic_hover, ui.window_maximized);
        paint_window_controls(cx, &ui.window_controls, bar, hover, maximized, ink);
    }
}

/// Paint the window controls on `bar`, matching the hit cells of
/// [`TopBar::window_control_at`] for the same rect, so the borderless
/// window keeps them on every screen (issue #268).
pub(super) fn paint_window_controls(
    cx: &mut PaintCx<'_>,
    controls: &WindowControls,
    bar: Rect,
    hover: Option<WindowControlRequest>,
    maximized: bool,
    ink: Color,
) {
    use WindowControlRequest::{Close, Minimize, Zoom};
    for (control, cell) in control_cells(controls, bar) {
        let center = Point2D::new(
            cell.origin.x + cell.size.x / 2.0,
            cell.origin.y + cell.size.y / 2.0,
        );
        let hovered = hover == Some(control);
        match controls.style {
            WindowControlStyle::Dots => {
                let color = match control {
                    Close => Color::rgb_u8(0xFF, 0x5F, 0x57),
                    Minimize => Color::rgb_u8(0xFE, 0xBC, 0x2E),
                    Zoom => Color::rgb_u8(0x28, 0xC8, 0x40),
                };
                paint_plate(cx, center, TRAFFIC_DOT, color);
                if hover.is_some() {
                    let glyph = Color::rgba_u8(0, 0, 0, 0.55);
                    match control {
                        Zoom => paint_plus(cx, center, 3.0, glyph, 1.3),
                        _ => paint_glyph(cx, control, center, 3.0, glyph, 1.3, maximized),
                    }
                }
            }
            WindowControlStyle::Caption => {
                let close = hovered && control == Close;
                if close {
                    cx.backend.fill_rect(cell, Color::rgb_u8(0xC4, 0x2B, 0x1C));
                } else if hovered {
                    cx.backend.fill_rect(cell, Color { a: 0.08, ..ink });
                }
                let glyph = if close { Color::WHITE } else { ink };
                paint_glyph(cx, control, center, 5.0, glyph, 1.0, maximized);
            }
            WindowControlStyle::Gnome => {
                let a = if hovered { 0.15 } else { 0.08 };
                paint_plate(cx, center, GNOME_PLATE, Color { a, ..ink });
                paint_glyph(cx, control, center, 4.0, ink, 1.5, maximized);
            }
        }
    }
}

fn paint_plate(cx: &mut PaintCx<'_>, center: Point2D, diameter: f32, color: Color) {
    let r = diameter / 2.0;
    let rect = Rect::xywh(center.x - r, center.y - r, diameter, diameter);
    let plate = jian_ui::div().size_full().rounded(r).bg(color);
    let _ = jian_kit::paint_element_into(cx.backend, rect, &jian_kit::Theme::default(), plate);
}

fn paint_plus(cx: &mut PaintCx<'_>, c: Point2D, r: f32, color: Color, width: f32) {
    let mut line = |from, to| cx.backend.stroke_line(from, to, color, width);
    line(Point2D::new(c.x - r, c.y), Point2D::new(c.x + r, c.y));
    line(Point2D::new(c.x, c.y - r), Point2D::new(c.x, c.y + r));
}

/// Close: a cross. Minimise: a bar. Maximise: a square, or two overlapping
/// ones when the click restores a maximised window.
fn paint_glyph(
    cx: &mut PaintCx<'_>,
    control: WindowControlRequest,
    c: Point2D,
    r: f32,
    color: Color,
    width: f32,
    maximized: bool,
) {
    let (left, top, right, bottom) = (c.x - r, c.y - r, c.x + r, c.y + r);
    let mut line = |x1, y1, x2, y2| {
        cx.backend
            .stroke_line(Point2D::new(x1, y1), Point2D::new(x2, y2), color, width)
    };
    match control {
        WindowControlRequest::Close => {
            line(left, top, right, bottom);
            line(left, bottom, right, top);
        }
        WindowControlRequest::Minimize => line(left, c.y, right, c.y),
        WindowControlRequest::Zoom => {
            let offset = if maximized { r / 2.0 } else { 0.0 };
            if maximized {
                line(left + offset, top, right, top);
                line(right, top, right, bottom - offset);
            }
            let side = 2.0 * r - offset;
            cx.backend
                .stroke_rect(Rect::xywh(left, top + offset, side, side), color, width);
        }
    }
}

#[cfg(test)]
#[path = "top_bar_window_control_tests.rs"]
mod tests;
