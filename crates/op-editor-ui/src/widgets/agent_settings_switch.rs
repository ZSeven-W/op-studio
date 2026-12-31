use crate::theme::Theme;
use crate::widgets::button::{kit_theme, paint_kit_surface};
use crate::widgets::PaintCx;
use crate::Rect;
use jian_kit::Switch;

pub(super) const SETTINGS_SWITCH_W: f32 = 36.0;
pub(super) const SETTINGS_SWITCH_H: f32 = 20.0;
const KNOB_INSET: f32 = 2.0;

/// Build a retained [`jian_kit::Switch`] with the settings track colors.
#[allow(dead_code)]
pub(super) fn build_kit_settings_switch(
    id: &'static str,
    label: &str,
    enabled: bool,
    theme: &Theme,
) -> Switch {
    let mut switch_theme = kit_theme(theme);
    switch_theme.accent = theme.status_success;
    switch_theme.surface_elevated = theme.switch_track_off;
    switch_theme.border_strong = theme.switch_track_off;
    Switch::new(id, label, enabled).theme(switch_theme)
}

/// Paint the 36×20 settings switch with a 16 px thumb and 2 px inset.
pub(super) fn paint_settings_switch(
    cx: &mut PaintCx<'_>,
    theme: &Theme,
    rect: Rect,
    enabled: bool,
) {
    let track_color = if enabled {
        theme.status_success
    } else {
        theme.switch_track_off
    };
    paint_kit_surface(
        cx.backend,
        theme,
        rect,
        rect.size.y / 2.0,
        Some(track_color),
        None,
    );
    let knob_size = (rect.size.y - KNOB_INSET * 2.0).max(0.0);
    let knob_x = if enabled {
        rect.origin.x + rect.size.x - KNOB_INSET - knob_size
    } else {
        rect.origin.x + KNOB_INSET
    };
    let knob = Rect::xywh(knob_x, rect.origin.y + KNOB_INSET, knob_size, knob_size);
    cx.backend.fill_oval(knob, theme.primary_foreground);
}
