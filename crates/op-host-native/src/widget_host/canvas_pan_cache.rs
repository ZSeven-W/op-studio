//! Canvas layer cache on `WidgetHostNative`.
//!
//! The canvas document pass (background, grid, nodes) paints through a
//! retained backend layer the size of the canvas, anchored to the document
//! on the device-pixel grid. A frame whose view and scene are unchanged
//! (hover, selection, caret, overlay redraws) blits the layer as one quad;
//! a pan builds the next layer from the previous one shifted by whole
//! device pixels and repaints only the strips it exposes, so a page with
//! thousands of nodes costs work proportional to what scrolled into view.
//! Dense pages also reuse the layer during zoom and single-node drags.
//! Text editing, animation, scene changes and pending images prevent reuse.

use super::WidgetHostNative;
use op_editor_ui::layout_scene::SceneNode;
use op_editor_ui::widgets::canvas_pan_layer::{CanvasPanLayer, DragPatch, ZoomBorder};
use op_editor_ui::{Point2D, Rect};

// On small pages a direct, exact draw is cheaper than retaining a separate
// drag background or scheduling a final sharp frame. Stop counting early.
const DENSE_PAGE_ROOTS: usize = 100;
const DENSE_PAGE_NODES: usize = 1024;

fn dense_page(nodes: &[SceneNode], remaining: &mut usize) -> bool {
    for node in nodes.iter().filter(|node| !node.hidden) {
        *remaining -= 1;
        if *remaining == 0 || dense_page(node.visible_children(), remaining) {
            return true;
        }
    }
    false
}

pub(in crate::widget_host) struct CanvasPanCache {
    key: u64,
    /// Layer bounds in logical screen/canvas coordinates at capture.
    bounds: Rect,
    /// Document origin (`canvas_rect.origin + pan`) when the layer was
    /// captured; pans project `bounds` by `doc_origin - this`.
    doc_origin: Point2D,
    zoom: f32,
    last_scale: f32,
    border: Option<ZoomBorder>,
    dpi: f32,
    canvas_rect: Rect,
    // A drag background omits the moving board. Only a matching Drop
    // patch may convert it back to a full page.
    drag: Option<op_editor_core::NodeId>,
    patch: Option<DragPatch>,
}

const MIN_PREVIEW_SCALE: f32 = 0.75;

impl CanvasPanCache {
    /// A shrinking image exposes the same strips on successive ticks.
    /// Render the outer band once at the minimum preview zoom into the
    /// other viewport-sized texture. Keep the original in the first slot.
    fn zoom_border(&mut self, scale: f32, pan: Point2D, builds: &mut u64) -> Option<ZoomBorder> {
        let shrinking = scale < self.last_scale && self.last_scale < 1.0;
        self.last_scale = scale;
        if scale >= 1.0 {
            return None;
        }
        let floor = MIN_PREVIEW_SCALE.max(op_editor_core::Viewport::MIN_ZOOM / self.zoom);
        if self.border.is_none() && shrinking && scale < 0.98 && scale > floor {
            let size = self.bounds.size;
            let offset = self.bounds.origin - self.doc_origin;
            // A point d away from the pinch focus uncovers d * (1 - scale).
            // Extrapolate from the observed gap. Any subsequent movement of
            // the focus is handled by the ordinary exposed-strip painter.
            let pivot = ((pan + offset * scale) / (1.0 - scale)).clamp(Point2D::ZERO, size);
            *builds += 1;
            self.border = Some(ZoomBorder {
                key: *builds,
                zoom: self.zoom * floor,
                bounds: Rect {
                    origin: offset * floor - pivot * (1.0 - floor),
                    size,
                },
            });
        }
        self.border
    }
}

impl WidgetHostNative {
    /// Capture the old position before the first in-place translation.
    /// Only clipped, untransformed boards have a simple erasure rectangle.
    pub(super) fn prepare_drag_layer(&mut self, id: &str) {
        use op_editor_ui::layout_scene::NodeKind;
        let Some(cache) = self.pan_cache.as_mut() else {
            return;
        };
        if cache.drag.is_some() || cache.patch.is_some() {
            return;
        }
        let Some(page) = self.layout_scene.active_page() else {
            return;
        };
        let Some((index, board)) = page
            .children
            .iter()
            .enumerate()
            .find(|(_, root)| root.find(id).is_some())
        else {
            return;
        };
        if board.kind == NodeKind::Frame
            && board.clip_content
            && board.effects.is_empty()
            && board.rotation == 0.0
            && board.stroke.is_none()
            && !board.flip_x
            && !board.flip_y
            && board.bounds.size.x > 0.0
            && board.bounds.size.y > 0.0
        {
            cache.patch = Some(DragPatch::Lift {
                index,
                old: board.bounds,
            });
        }
    }

    /// The authoritative release layout changed just this board. A cache
    /// excluding that very board is still a complete static background.
    pub(super) fn finish_drag_layer(&mut self, index: usize) {
        if let Some(cache) = &mut self.pan_cache {
            if cache.drag.as_ref().is_some_and(|id| {
                self.layout_scene
                    .active_page()
                    .and_then(|p| p.children.get(index))
                    .is_some_and(|root| root.find(id.as_str()).is_some())
            }) {
                cache.patch = Some(DragPatch::Drop { index });
            } else {
                self.drop_pan_cache();
            }
        }
    }

    /// Whether document content is stable enough to retain this frame.
    pub(in crate::widget_host) fn pan_cache_usable(&self) -> bool {
        self.preview.is_none()
            && self
                .layout_transition
                .as_ref()
                .is_none_or(|transition| !transition.is_active(self.now_ms))
            && op_editor_core::agent_indicators::snapshot_at_if_active(self.now_ms).is_none()
            && self.editor_state.editor_ui.starter_ghost.is_none()
            && self.editor_state.ui.text_editing.is_none()
            && !op_editor_ui::shader_clock::animated_shader_on_screen()
            && !op_editor_ui::widgets::canvas_paint_scene::motion_timeline_playing(
                &self.editor_state,
            )
            && !images_still_loading()
    }

    /// The layer the canvas should paint its document pass through this
    /// frame. `None` paints the canvas directly.
    pub(in crate::widget_host) fn plan_pan_layer(
        &mut self,
        canvas_rect: Rect,
        dpi: f32,
    ) -> Option<CanvasPanLayer> {
        self.zoom_preview_pending = false;
        let zooming = self.fast_interaction_active() && self.last_gesture_was_zoom;
        let dragging = self.node_drag.is_some_and(|drag| drag.moved);
        let unsupported_drag = dragging && (zooming || self.editor_state.selection_count() != 1);
        let small_gesture = (zooming || dragging)
            && !self.layout_scene.active_page().is_some_and(|page| {
                let mut remaining = DENSE_PAGE_NODES;
                page.children.len() >= DENSE_PAGE_ROOTS
                    || dense_page(&page.children, &mut remaining)
            });
        if unsupported_drag
            || small_gesture
            || !self.pan_cache_usable()
            || canvas_rect.size.x <= 0.0
            || canvas_rect.size.y <= 0.0
        {
            self.pan_cache = None;
            return None;
        }
        let drag = dragging.then(|| self.editor_state.selection.anchor.clone());
        let dpi = dpi.max(0.5);
        let viewport = &self.editor_state.viewport;
        let zoom = viewport.zoom;
        let doc_origin = Point2D::new(
            canvas_rect.origin.x + viewport.pan_x,
            canvas_rect.origin.y + viewport.pan_y,
        );
        // While a gesture is live, keep layers on the document-anchored
        // device grid so pans can copy whole device pixels from the previous
        // layer. Once settled, snap to the canvas/screen device grid so the
        // retained texture is presented 1:1 (document-anchored bounds land at
        // a fractional screen offset for fractional pans and resample the
        // whole canvas, softening text).
        // The settled layer snaps to the canvas/screen device grid so the
        // retained texture is presented 1:1 (a document-anchored layer lands
        // at a fractional screen offset for fractional pans and resamples
        // the whole canvas, softening text).
        let screen_bounds = {
            let x0 = (canvas_rect.origin.x * dpi).floor() as i64;
            let y0 = (canvas_rect.origin.y * dpi).floor() as i64;
            let x1 = ((canvas_rect.origin.x + canvas_rect.size.x) * dpi).ceil() as i64;
            let y1 = ((canvas_rect.origin.y + canvas_rect.size.y) * dpi).ceil() as i64;
            Rect {
                origin: Point2D::new(x0 as f32 / dpi, y0 as f32 / dpi),
                size: Point2D::new((x1 - x0) as f32 / dpi, (y1 - y0) as f32 / dpi),
            }
        };
        let shifted_bounds = |cache: &CanvasPanCache| Rect {
            origin: Point2D::new(
                doc_origin.x + cache.bounds.origin.x - cache.doc_origin.x,
                doc_origin.y + cache.bounds.origin.y - cache.doc_origin.y,
            ),
            size: cache.bounds.size,
        };
        let pixels_aligned = |a: Rect, b: Rect| {
            [
                (a.origin.x - b.origin.x) * dpi,
                (a.origin.y - b.origin.y) * dpi,
            ]
            .into_iter()
            .all(|v| (v - v.round()).abs() < 1e-3)
        };
        let on_screen_grid = |bounds: Rect| pixels_aligned(bounds, screen_bounds);
        let covers = |outer: Rect, inner: Rect| {
            outer.origin.x <= inner.origin.x + 1e-3
                && outer.origin.y <= inner.origin.y + 1e-3
                && outer.origin.x + outer.size.x >= inner.origin.x + inner.size.x - 1e-3
                && outer.origin.y + outer.size.y >= inner.origin.y + inner.size.y - 1e-3
        };
        // A source-aligned replacement grid covering the canvas: keeps a pan
        // copy on whole device pixels even when the prior layer's grid phase
        // differs from the screen grid.
        let grid_covering_canvas = |grid_origin: Point2D| -> Rect {
            let left = ((canvas_rect.origin.x - grid_origin.x) * dpi).floor() as i64;
            let top = ((canvas_rect.origin.y - grid_origin.y) * dpi).floor() as i64;
            let right =
                ((canvas_rect.origin.x + canvas_rect.size.x - grid_origin.x) * dpi).ceil() as i64;
            let bottom =
                ((canvas_rect.origin.y + canvas_rect.size.y - grid_origin.y) * dpi).ceil() as i64;
            Rect {
                origin: Point2D::new(
                    grid_origin.x + left as f32 / dpi,
                    grid_origin.y + top as f32 / dpi,
                ),
                size: Point2D::new((right - left) as f32 / dpi, (bottom - top) as f32 / dpi),
            }
        };
        let live_gesture = self.fast_interaction_active();
        // A side panel opening shrinks the viewport but leaves document
        // pixels intact. The source keeps its original extent so we crop
        // it at 1:1 or repaint only strips exposed by a larger viewport.
        let mut previous = self.pan_cache.take().filter(|c| {
            c.dpi == dpi
                && match c.patch {
                    Some(DragPatch::Lift { .. }) => drag.is_some(),
                    Some(DragPatch::Drop { .. }) => drag.is_none(),
                    None => c.drag == drag,
                }
        });
        // Project the *original* sharp raster into the current viewport.
        // Never re-sample a preview into the cache (progressive blur). Large
        // changes get a fresh anchor to bound distortion and exposed area.
        if let Some(cache) = previous.as_mut().filter(|c| {
            zooming && c.zoom != zoom && c.canvas_rect == canvas_rect && c.patch.is_none()
        }) {
            let scale = zoom / cache.zoom;
            if (MIN_PREVIEW_SCALE..=1.5).contains(&scale) {
                let border = cache.zoom_border(
                    scale,
                    doc_origin - canvas_rect.origin,
                    &mut self.pan_cache_builds,
                );
                let offset = cache.bounds.origin - cache.doc_origin;
                let layer = CanvasPanLayer {
                    key: cache.key,
                    bounds: Rect {
                        origin: Point2D::new(
                            doc_origin.x + offset.x * scale,
                            doc_origin.y + offset.y * scale,
                        ),
                        size: cache.bounds.size * scale,
                    },
                    source: None,
                    preview_from_zoom: Some(cache.zoom),
                    border,
                    patch: None,
                };
                self.pan_cache = previous;
                self.zoom_preview_pending = true;
                self.interaction_hot_until_ms = self.interaction_hot_until_ms.max(
                    self.now_ms
                        .saturating_add(super::host_requests::INTERACTION_HOT_MS),
                );
                self.pan_cache_blits += 1;
                return Some(layer);
            }
        }
        let mut previous = previous.filter(|c| c.zoom == zoom);
        if let Some(cache) = previous.as_mut() {
            let shifted = shifted_bounds(cache);
            let screen_crisp = on_screen_grid(cache.bounds) && on_screen_grid(shifted);
            let stationary = (cache.doc_origin.x - doc_origin.x).abs() < 1e-4
                && (cache.doc_origin.y - doc_origin.y).abs() < 1e-4;
            // Crop at presentation time. No allocation or copy is needed
            // when the existing raster already covers the viewport on the
            // sharp screen grid, or while a live gesture is still hot and we
            // are only holding the view steady between pan ticks.
            if cache.patch.is_none()
                && covers(shifted, screen_bounds)
                && (screen_crisp || (live_gesture && stationary))
            {
                cache.canvas_rect = canvas_rect;
                cache.last_scale = 1.0;
                self.pan_cache_blits += 1;
                if !screen_crisp {
                    self.zoom_preview_pending = true;
                    self.interaction_hot_until_ms = self.interaction_hot_until_ms.max(
                        self.now_ms
                            .saturating_add(super::host_requests::INTERACTION_HOT_MS),
                    );
                }
                let layer = CanvasPanLayer {
                    key: cache.key,
                    bounds: shifted,
                    source: None,
                    preview_from_zoom: None,
                    border: None,
                    patch: None,
                };
                self.pan_cache = previous;
                return Some(layer);
            }
        }
        let stationary = previous.as_ref().is_some_and(|cache| {
            (cache.doc_origin.x - doc_origin.x).abs() < 1e-4
                && (cache.doc_origin.y - doc_origin.y).abs() < 1e-4
        });
        let previous_on_screen_grid = previous.as_ref().is_some_and(|c| on_screen_grid(c.bounds));
        // Once the view is stationary on a held non-screen layer, rebuild
        // once on the sharp screen grid instead of copying blurred pixels.
        let settle_fresh = stationary
            && !previous_on_screen_grid
            && !live_gesture
            && previous.as_ref().is_some_and(|c| c.patch.is_none());
        let target_bounds =
            if previous.is_none() || settle_fresh || (stationary && previous_on_screen_grid) {
                screen_bounds
            } else if let Some(cache) = previous.as_ref() {
                grid_covering_canvas(shifted_bounds(cache).origin)
            } else {
                screen_bounds
            };
        let patch = previous.as_ref().and_then(|cache| cache.patch);
        let source = previous.and_then(|cache| {
            if settle_fresh {
                return None;
            }
            let shifted = shifted_bounds(&cache);
            if !pixels_aligned(shifted, target_bounds) {
                return None;
            }
            self.pan_cache_scrolls += 1;
            Some((cache.key, shifted))
        });
        self.pan_cache_builds += 1;
        let key = self.pan_cache_builds;
        self.pan_cache = Some(CanvasPanCache {
            key,
            bounds: target_bounds,
            doc_origin,
            zoom,
            last_scale: 1.0,
            border: None,
            dpi,
            canvas_rect,
            drag,
            patch: None,
        });
        if !on_screen_grid(target_bounds) {
            // The layer sits on a moved pan grid; schedule the settle
            // repaint that rebuilds it on the sharp screen grid once the
            // view stops changing.
            self.zoom_preview_pending = true;
            self.interaction_hot_until_ms = self.interaction_hot_until_ms.max(
                self.now_ms
                    .saturating_add(super::host_requests::INTERACTION_HOT_MS),
            );
        }
        Some(CanvasPanLayer {
            key,
            bounds: target_bounds,
            source,
            patch,
            border: None,
            preview_from_zoom: None,
        })
    }

    /// After a frame painted through the layer: a layer that just queued
    /// image decodes captured placeholders, so it must not be reused.
    pub(in crate::widget_host) fn settle_pan_layer(&mut self) {
        if self.pan_cache.is_some() && images_still_loading() {
            self.drop_pan_cache();
        }
    }

    /// Clear any pan-cache bookkeeping state (called on document/scene mutation).
    pub(in crate::widget_host) fn drop_pan_cache(&mut self) {
        self.pan_cache = None;
        self.zoom_preview_pending = false;
    }

    /// Observability: `(blit_frames, scroll_refreshes, layer_builds)` counters.
    pub fn pan_cache_stats(&self) -> (u64, u64, u64) {
        (
            self.pan_cache_blits,
            self.pan_cache_scrolls,
            self.pan_cache_builds,
        )
    }

    /// Observability: whether a pan/zoom gesture is hot. Used by the slow-frame log.
    pub fn interaction_degrade_active(&self) -> bool {
        self.fast_interaction_active()
    }
}

fn images_still_loading() -> bool {
    use op_editor_ui::widgets::canvas_viewport_image as images;
    images::has_pending_decodes()
        || images::has_in_flight_decodes()
        || images::has_pending_remote_image_requests()
}

#[cfg(test)]
#[path = "canvas_pan_cache_tests.rs"]
mod tests;
