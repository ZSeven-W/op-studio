//! Read-only Home example viewer. Resolve the shipped document once, then
//! paint one real board at the requested scale without opening an editor.
use super::{copy, fade, HomeSurface, StudioPalette};
use crate::layout_scene::LayoutScene;
use crate::widgets::{
    canvas_viewport_paint::paint_node,
    icons::{draw_icon, Icon},
    PaintCx,
};
use crate::{Color, Point2D, Rect};
pub use op_editor_core::editor_ui_state::home::preview::Action;
use op_editor_core::{
    editor_ui_state::home::preview::ExamplePreview,
    scene_template_catalog::{scene_template_document, scene_template_document_route},
    web_assets::{self, WebAssetState},
    HomeHit, HomeState,
};
use std::{cell::RefCell, rc::Rc};

#[path = "home_surface_preview_paint.rs"]
mod drawing;
pub(super) use drawing::{paint, paint_expand};

type CachedScene = (&'static str, Rc<LayoutScene>);
thread_local! {
    // A single immutable example per UI thread, never a document snapshot.
    static LAST: RefCell<Option<CachedScene>> = const { RefCell::new(None) };
}

fn scene(view: &ExamplePreview) -> Option<Rc<LayoutScene>> {
    LAST.with(|slot| {
        if let Some((key, cached)) = &*slot.borrow() {
            if *key == view.template {
                return Some(Rc::clone(cached));
            }
        }
        let source = scene_template_document(view.template)?;
        let doc = jian_ops_schema::load_str(source).ok()?.value;
        let loaded = Rc::new(op_pen_loader::pen_document_to_layout_scene(
            &doc,
            &Default::default(),
            0,
        ));
        if loaded.active_page()?.children.is_empty() {
            return None;
        }
        *slot.borrow_mut() = Some((view.template, Rc::clone(&loaded)));
        Some(loaded)
    })
}

fn count(view: &ExamplePreview) -> usize {
    let Some(scene) = scene(view) else { return 0 };
    if view.single {
        1
    } else {
        scene.active_page().map_or(0, |p| p.children.len())
    }
}

fn request(view: &ExamplePreview) {
    if scene_template_document(view.template).is_none() {
        if let Some(route) = scene_template_document_route(view.template) {
            web_assets::request(route);
        }
    }
}

fn loading(view: &ExamplePreview) -> bool {
    scene_template_document_route(view.template)
        .is_some_and(|route| web_assets::state(route) == WebAssetState::Pending)
}

pub(crate) fn open(home: &mut HomeState, hit: HomeHit) {
    home.preview_example(hit);
    if let Some(view) = &home.preview {
        request(view);
    }
}

pub fn step(home: &mut HomeState, forward: bool) -> bool {
    let Some(view) = &mut home.preview else {
        return false;
    };
    view.step(forward, count(view));
    true
}

pub(crate) fn control(home: &mut HomeState, action: Action) {
    let Some(view) = &mut home.preview else {
        return;
    };
    match action {
        Action::Close => {
            home.close_preview();
        }
        Action::Next | Action::Previous => view.step(action == Action::Next, count(view)),
        Action::ZoomOut => view.zoom_by(1. / 1.5, [0.; 2]),
        Action::ZoomIn => view.zoom_by(1.5, [0.; 2]),
        Action::Fit => view.fit(),
        Action::Retry => request(view),
        _ => {}
    }
}

struct Layout {
    panel: Rect,
    stage: Rect,
    buttons: Vec<(Action, Rect)>,
    counter: Option<Rect>,
    total: usize,
}

impl Layout {
    fn new(view: &ExamplePreview, viewport: Rect) -> Self {
        let small = viewport.size.x < 600.;
        let margin = if small {
            6.
        } else {
            (viewport.size.y * 0.04).clamp(10., 36.)
        };
        let w = (viewport.size.x - margin * 2.).clamp(1., 1380.);
        let h = (viewport.size.y - margin * 2.).max(1.);
        let x = (viewport.size.x - w) * 0.5;
        let bar = (h * 0.22).clamp(36., 58.);
        let panel = Rect::xywh(x, margin, w, h);
        let stage = Rect::xywh(x, margin + bar, w, (h - bar * 2.).max(1.));
        let mut buttons = Vec::with_capacity(7);
        let total = count(view);
        let cy = margin + bar * 0.5;
        let close = Rect::xywh(x + w - 50., cy - 21., 42., 42.);
        buttons.push((Action::Close, close));
        let use_w = (w * 0.37).clamp(72., 154.);
        if w > 226. && total > 0 {
            buttons.push((
                Action::Use,
                Rect::xywh(close.origin.x - use_w - 6., cy - 17., use_w, 34.),
            ));
        }
        if total == 0 && !loading(view) {
            buttons.push((
                Action::Retry,
                Rect::xywh(x + w * 0.5 - 69., margin + h * 0.5 - 21., 138., 42.),
            ));
        }
        let multi = total > 1;
        let scale = (w / if multi { 368. } else { 198. }).min(1.);
        let y = margin + h - bar * 0.5 - 21.;
        let mut left = x + w * 0.5 - (if multi { 176. } else { 92. }) * scale;
        let mut slot = |width: f32| {
            let rect = Rect::xywh(left, y, width * scale, 42.);
            left += width * scale;
            rect
        };
        let mut counter = None;
        if multi {
            buttons.push((Action::Previous, slot(46.)));
            counter = Some(slot(58.));
            buttons.push((Action::Next, slot(46.)));
            slot(18.);
        }
        if total > 0 {
            buttons.push((Action::ZoomOut, slot(46.)));
            buttons.push((Action::Fit, slot(92.)));
            buttons.push((Action::ZoomIn, slot(46.)));
        }
        Self {
            panel,
            stage,
            buttons,
            counter,
            total,
        }
    }

    fn enabled(&self, view: &ExamplePreview, action: Action) -> bool {
        match action {
            Action::Previous => view.page > 0,
            Action::Next => view.page + 1 < self.total,
            Action::ZoomOut => view.zoom > 1.,
            Action::ZoomIn => view.zoom < 8.,
            _ => true,
        }
    }

    fn board(&self, bounds: Rect, view: &ExamplePreview) -> (Point2D, f32, Point2D) {
        let pad = if self.stage.size.x < 600. { 12. } else { 22. };
        let fit = (self.stage.size - Point2D::splat(pad * 2.)).max(Point2D::ONE)
            / bounds.size.max(Point2D::ONE);
        let zoom = fit.x.min(fit.y) * view.zoom;
        let size = bounds.size * zoom;
        let max_pan = ((size - self.stage.size) * 0.5 + Point2D::splat(pad)).max(Point2D::ZERO);
        let pan = Point2D::from_array(view.pan).clamp(-max_pan, max_pan);
        (
            self.stage.origin + (self.stage.size - size) * 0.5 + pan,
            zoom,
            pan,
        )
    }
}

pub(super) fn hit(view: &ExamplePreview, viewport: Rect, point: Point2D) -> HomeHit {
    let layout = Layout::new(view, viewport);
    for &(action, rect) in &layout.buttons {
        if rect.contains(point) {
            return HomeHit::Preview(if layout.enabled(view, action) {
                action
            } else {
                Action::Background
            });
        }
    }
    HomeHit::Preview(if !layout.panel.contains(point) {
        Action::Close
    } else if layout.stage.contains(point) {
        Action::Stage
    } else {
        Action::Background
    })
}

pub(crate) fn focus_targets(view: &ExamplePreview, viewport: Rect) -> Vec<(HomeHit, Rect)> {
    let layout = Layout::new(view, viewport);
    layout
        .buttons
        .iter()
        .filter(|(action, _)| layout.enabled(view, *action))
        .map(|(action, r)| (HomeHit::Preview(*action), *r))
        .collect()
}

fn clamp_pan(view: &mut ExamplePreview, layout: &Layout) {
    if let Some(scene) = scene(view) {
        if let Some(board) = scene.active_page().and_then(|p| p.children.get(view.page)) {
            view.pan = layout.board(board.bounds, view).2.to_array();
        }
    }
}

pub fn wheel(home: &mut HomeState, viewport: Rect, point: Point2D, delta_y: f32) -> bool {
    let Some(view) = &mut home.preview else {
        return false;
    };
    let layout = Layout::new(view, viewport);
    if layout.stage.contains(point) && delta_y.is_finite() {
        let anchor = point - layout.stage.origin - layout.stage.size * 0.5;
        view.zoom_by((delta_y * 0.006).clamp(-0.4, 0.4).exp(), anchor.to_array());
        clamp_pan(view, &layout);
    }
    true
}

pub(crate) fn drag(home: &mut HomeState, viewport: Rect, point: Point2D) -> bool {
    if home.pressed != Some(HomeHit::Preview(Action::Stage)) {
        return false;
    }
    let Some(view) = &mut home.preview else {
        return false;
    };
    let Some(last) = view.drag_from.replace(point.to_array()) else {
        return false;
    };
    view.pan = (Point2D::from_array(view.pan) + point - Point2D::from_array(last)).to_array();
    let layout = Layout::new(view, viewport);
    clamp_pan(view, &layout);
    true
}

#[cfg(test)]
#[path = "home_surface_preview_tests.rs"]
mod tests;
