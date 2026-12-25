//! The LayerPanel's Pages / Layers scrollbars, laid out from
//! [`LayerRegions`], the same source paint and hit-test use. They share
//! the slides list's [`RailScrollbar`] look: a thin thumb that widens while
//! hovered or dragged.

use crate::widgets::layer_panel::LayerPanel;
use crate::widgets::layer_panel_walkers::LayerRegions;
use crate::widgets::rail_scrollbar::RailScrollbar;
use crate::widgets::PaintCx;
use crate::{Point2D, Rect};
use op_editor_core::editor_ui_state::LayerScrollRegion;

const REGIONS: [LayerScrollRegion; 2] = [LayerScrollRegion::Pages, LayerScrollRegion::Layers];

impl LayerPanel {
    /// Scrollbar of the Pages or Layers viewport of the panel painted
    /// into `rect`.
    pub(crate) fn scrollbar(
        &self,
        rect: Rect,
        r: &LayerRegions,
        region: LayerScrollRegion,
    ) -> RailScrollbar {
        let (top, view, scroll) = match region {
            LayerScrollRegion::Pages => (r.pages_rows_top, r.pages_view_h, r.pages),
            LayerScrollRegion::Layers => (r.layers_rows_top, r.layers_view_h, r.layers),
        };
        RailScrollbar::new(
            Rect::xywh(rect.origin.x, top, rect.size.x, view.max(0.0)),
            view + scroll.max_offset,
            scroll.offset,
        )
    }

    /// The overflowing region whose scrollbar track, in the panel painted
    /// into `rect`, is under `point`. Touch chrome scrolls by dragging the
    /// rows, so it has no track to press or hover.
    pub fn scrollbar_at(&self, rect: Rect, point: Point2D) -> Option<LayerScrollRegion> {
        if self.metrics.touch {
            return None;
        }
        let r = self.regions(rect);
        REGIONS
            .into_iter()
            .find(|region| self.scrollbar(rect, &r, *region).hit(point))
    }

    /// Paint the thumb of every overflowing region.
    pub(crate) fn paint_scrollbars(&self, cx: &mut PaintCx<'_>, rect: Rect, r: &LayerRegions) {
        for region in REGIONS {
            let expanded = self.scrollbars.is_active(region);
            self.scrollbar(rect, r, region)
                .paint(cx, &self.theme, expanded);
        }
    }
}
