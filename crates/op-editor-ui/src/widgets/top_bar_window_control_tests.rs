//! Placement and look of the window controls per desktop style.

use super::*;
use crate::widgets::{HomeSurface, WorkspaceSurface};
use op_editor_core::{TopBarButton, WindowControlRequest::*};

const W: f32 = 1200.0;
const H: f32 = 800.0;

fn state_with(controls: WindowControls) -> EditorState {
    let mut state = EditorState::new();
    state.editor_ui.window_controls = controls;
    state
}

/// The OS styles, at the right edge and — as GNOME allows — at the left.
fn os_layouts() -> [WindowControls; 3] {
    [
        WindowControls::trailing(WindowControlStyle::Caption),
        WindowControls::trailing(WindowControlStyle::Gnome),
        WindowControls {
            style: WindowControlStyle::Gnome,
            left: vec![Close, Minimize, Zoom],
            right: Vec::new(),
        },
    ]
}

fn assert_clear(state: &EditorState, chrome: &[Rect]) {
    let bar = window_control_bar(state, W);
    for (control, cell) in control_cells(&state.editor_ui.window_controls, bar) {
        let center = Point2D::new(cell.origin.x + cell.size.x / 2.0, bar.size.y / 2.0);
        assert_eq!(window_control_at(state, W, center), Some(control));
        assert!(cell.origin.x >= 0.0 && cell.origin.x + cell.size.x <= W);
        for rect in chrome {
            assert!(
                rect.origin.x + rect.size.x <= cell.origin.x
                    || rect.origin.x >= cell.origin.x + cell.size.x,
                "{control:?} {cell:?} overlaps {rect:?}"
            );
        }
    }
}

#[test]
fn trailing_controls_sit_at_the_right_edge_with_close_last() {
    let state = state_with(WindowControls::trailing(WindowControlStyle::Caption));
    let at = |x: f32| window_control_at(&state, W, Point2D::new(x, 1.0));
    assert_eq!(at(W - 1.0), Some(Close));
    assert_eq!(at(W - CAPTION_W - 1.0), Some(Zoom));
    assert_eq!(at(W - CAPTION_W * 2.0 - 1.0), Some(Minimize));
    assert_eq!(at(W - CAPTION_W * 3.0 - 1.0), None);
    assert_eq!(at(PAD), None);
}

#[test]
fn every_header_keeps_its_buttons_clear_of_the_controls() {
    for controls in os_layouts() {
        let mut state = state_with(controls);
        let bar = TopBar::for_editor_ui(&state.editor_ui);
        let rect = window_control_bar(&state, W);
        let buttons = [
            TopBarButton::ToggleSidebar,
            TopBarButton::ToggleFileMenu,
            TopBarButton::TogglePreview,
            TopBarButton::ToggleFullscreen,
        ];
        assert_clear(&state, &buttons.map(|b| bar.button_rect(rect, b).unwrap()));

        state.editor_ui.home.visible = true;
        let home = HomeSurface::for_editor(&state).unwrap().layout(W, H);
        assert_clear(&state, &[home.language, home.professional, home.open_file]);

        state.editor_ui.home.visible = false;
        state.editor_ui.workspace.visible = true;
        let workspace = WorkspaceSurface::for_editor(&state).unwrap().layout(W, H);
        let chrome = [workspace.back, workspace.export, workspace.professional];
        assert_clear(&state, &chrome);
    }
}

#[derive(Default)]
struct Capture {
    fills: Vec<Color>,
    outlines: Vec<Rect>,
}

impl crate::RenderBackend for Capture {
    fn begin_frame(&mut self) {}
    fn end_frame(&mut self) {}
    fn fill_rect(&mut self, _: Rect, color: Color) {
        self.fills.push(color);
    }
    fn stroke_rect(&mut self, rect: Rect, _: Color, _: f32) {
        self.outlines.push(rect);
    }
    fn draw_text(&mut self, _: &crate::TextLayout, _: Point2D) {}
    fn clip_rect(&mut self, _: Rect) {}
    fn stroke_line(&mut self, _: Point2D, _: Point2D, _: Color, _: f32) {}
    fn fill_round_rect(&mut self, _: Rect, _: f32, _: Color) {}
    fn stroke_round_rect(&mut self, _: Rect, _: f32, _: Color, _: f32) {}
    fn stroke_svg_path(&mut self, _: &str, _: Point2D, _: f32, _: Color, _: f32) {}
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: Point2D) {}
    fn resize(&mut self, _: u32, _: u32) {}
    fn dpi_scale(&self) -> f32 {
        1.0
    }
}

fn paint_caption(hover: Option<WindowControlRequest>, maximized: bool) -> Capture {
    let mut backend = Capture::default();
    paint_window_controls(
        &mut PaintCx {
            backend: &mut backend,
        },
        &WindowControls::trailing(WindowControlStyle::Caption),
        Rect::xywh(0.0, 0.0, W, TOP_BAR_HEIGHT),
        hover,
        maximized,
        Color::BLACK,
    );
    backend
}

#[test]
fn only_a_hovered_caption_close_turns_red() {
    assert!(paint_caption(None, false).fills.is_empty());
    let red = Color::rgb_u8(0xC4, 0x2B, 0x1C);
    assert_eq!(paint_caption(Some(Close), false).fills, [red]);
    let wash = paint_caption(Some(Minimize), false).fills;
    assert_eq!(wash.len(), 1);
    assert_ne!(wash[0], red);
}

#[test]
fn the_maximize_square_shrinks_behind_a_second_one_when_restoring() {
    let maximize = paint_caption(None, false).outlines[0];
    let restore = paint_caption(None, true).outlines[0];
    assert!(restore.size.x < maximize.size.x);
    assert_eq!(restore.origin.x, maximize.origin.x);
    assert!(restore.origin.y > maximize.origin.y);
}
