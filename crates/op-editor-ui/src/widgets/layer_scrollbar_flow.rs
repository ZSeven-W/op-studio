//! Shared input flow for the LayerPanel's Pages / Layers scrollbars. Both
//! hosts reach [`press`] through `press_flow::layer_panel_press` (ahead of
//! the rows), feed pointer moves to [`drag`] while a drag is in flight and
//! end it with [`release`]; their layer-panel hover pass records the
//! hovered track with [`hover`]. The hosts keep only their platform tails.

use crate::widgets::layer_panel::LayerPanel;
use crate::{Point2D, Rect};
use op_editor_core::editor_ui_state::{LayerScrollRegion, LayerScrollbarDrag};
use op_editor_core::EditorState;

/// A press on the scrollbar track of an overflowing Pages or Layers
/// viewport grabs the thumb; a press beside the thumb first centres it on
/// the pointer. Returns whether the press was taken: with rows that fit, or
/// on touch chrome, the press belongs to the rows.
pub fn press(state: &mut EditorState, panel: &LayerPanel, rect: Rect, point: Point2D) -> bool {
    let Some(region) = panel.scrollbar_at(rect, point) else {
        return false;
    };
    let bar = panel.scrollbar(rect, &panel.regions(rect), region);
    let Some(grab_y) = bar.begin_drag(state.editor_ui.layer_scroll_mut(region), point.y) else {
        return false;
    };
    let track = bar.track();
    state.editor_ui.layer_scrollbar.drag = Some(LayerScrollbarDrag {
        region,
        grab_y,
        track_top: track.origin.y,
        track_len: track.size.y,
        content: bar.content(),
        min_thumb: bar.min_thumb_length(),
    });
    true
}

/// Follow a pointer move. Returns whether a scrollbar drag owns the move
/// (the host repaints); `false` when no drag is in flight.
pub fn drag(state: &mut EditorState, point: Point2D) -> bool {
    state.editor_ui.drag_layer_scrollbar(point.y)
}

/// End a scrollbar drag. Returns whether one was in flight.
pub fn release(state: &mut EditorState) -> bool {
    state.editor_ui.layer_scrollbar.drag.take().is_some()
}

/// Record the scrollbar track under the pointer (its thumb widens). Returns
/// whether that changed.
pub fn hover(state: &mut EditorState, region: Option<LayerScrollRegion>) -> bool {
    let hover = &mut state.editor_ui.layer_scrollbar.hover;
    let changed = *hover != region;
    *hover = region;
    changed
}
