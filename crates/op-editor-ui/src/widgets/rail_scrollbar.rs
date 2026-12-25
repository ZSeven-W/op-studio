//! Scrollbar of a left-rail list (the slides tab's list and the
//! LayerPanel's Pages / Layers rows): a thumb at the list's right edge that
//! widens while active, over a track a press grabs. One geometry feeds
//! paint, the press and the drag.

use crate::theme::Theme;
use crate::widgets::PaintCx;
use crate::{Color, Point2D, Rect};
use jian_core::scroll::ScrollState;

/// Gap between the track and the list's right edge, which keeps the track
/// clear of the rail's width-resize gutter.
const RESIZE_CLEARANCE: f32 = 5.0;
const TRACK_WIDTH: f32 = 10.0;

/// Scrollbar of a list showing `list` (screen space) of `content` px of
/// rows, scrolled `offset` px.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RailScrollbar {
    list: Rect,
    content: f32,
    offset: f32,
}

impl RailScrollbar {
    pub(crate) fn new(list: Rect, content: f32, offset: f32) -> Self {
        Self {
            list,
            content,
            offset,
        }
    }

    /// The pressable track, the list's full height.
    pub(crate) fn track(&self) -> Rect {
        Rect::xywh(
            self.list.origin.x + self.list.size.x - RESIZE_CLEARANCE - TRACK_WIDTH,
            self.list.origin.y,
            TRACK_WIDTH,
            self.list.size.y,
        )
    }

    /// Height of the rows the list scrolls through.
    pub(crate) fn content(&self) -> f32 {
        self.content
    }

    pub(crate) fn min_thumb_length(&self) -> f32 {
        24.0_f32.min(self.list.size.y * 0.5)
    }

    /// The thumb, at the track's right edge, or `None` when the rows fit.
    pub(crate) fn thumb(&self, expanded: bool) -> Option<Rect> {
        let track = self.track();
        let thumb = ScrollState {
            offset: self.offset,
        }
        .thumb(
            track.size.y,
            self.content,
            self.list.size.y,
            self.min_thumb_length(),
        )?;
        let width = if expanded { 8.0 } else { 4.0 };
        Some(Rect::xywh(
            track.origin.x + track.size.x - width,
            track.origin.y + thumb.offset,
            width,
            thumb.len,
        ))
    }

    /// Whether `point` is on the track (edges included) of a list whose
    /// rows overflow.
    pub(crate) fn hit(&self, point: Point2D) -> bool {
        self.content > self.list.size.y && self.track().contains(point)
    }

    pub(crate) fn paint(&self, cx: &mut PaintCx<'_>, theme: &Theme, expanded: bool) {
        if let Some(thumb) = self.thumb(expanded) {
            cx.backend.fill_round_rect(
                thumb,
                thumb.size.x * 0.5,
                Color {
                    a: if expanded { 0.85 } else { 0.5 },
                    ..theme.muted_foreground
                },
            );
        }
    }

    /// Start a thumb drag from a press at `pointer_y`: a press on the thumb
    /// keeps its place on it; one beside it centres the thumb on the
    /// pointer first. Returns the pointer's offset from the thumb top, or
    /// `None` when the rows fit.
    pub(crate) fn begin_drag(&self, scroll: &mut ScrollState, pointer_y: f32) -> Option<f32> {
        let thumb = self.thumb(true)?;
        let grab = pointer_y - thumb.origin.y;
        if (0.0..=thumb.size.y).contains(&grab) {
            return Some(grab);
        }
        let grab = thumb.size.y * 0.5;
        self.drag(scroll, pointer_y, grab);
        Some(grab)
    }

    /// Scroll so the thumb top sits `grab_y` above `pointer_y`. Returns
    /// whether the offset changed.
    pub(crate) fn drag(&self, scroll: &mut ScrollState, pointer_y: f32, grab_y: f32) -> bool {
        let previous = scroll.offset;
        let track = self.track();
        scroll.set_from_thumb(
            pointer_y - track.origin.y - grab_y,
            track.size.y,
            self.content,
            self.list.size.y,
            self.min_thumb_length(),
        );
        previous != scroll.offset
    }
}
