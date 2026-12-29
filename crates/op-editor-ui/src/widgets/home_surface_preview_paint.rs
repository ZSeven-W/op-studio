//! Paint the example at the requested resolution, without editor overlays.
use super::*;
use crate::widgets::home_surface::paint::cards::text_weighted;
use crate::widgets::studio_focus_ring::paint_focus_ring;

fn label(cx: &mut PaintCx<'_>, area: Rect, text: &str, size: f32, color: Color, center: bool) {
    let display = crate::util::ellipsize_to_width(text, (area.size.x - 6.).max(1.), |s| {
        cx.backend
            .measure_text_family_styled(s, size, copy::SANS, 600, false)
    });
    let w = cx
        .backend
        .measure_text_family_styled(&display, size, copy::SANS, 600, false);
    let x = area.origin.x + if center { (area.size.x - w) * 0.5 } else { 0. };
    text_weighted(
        cx,
        &display,
        Point2D::new(x, jian_widgets::centered_text_baseline_y(area, size)),
        size,
        color,
        600,
    );
}

fn glyph(cx: &mut PaintCx<'_>, area: Rect, icon: Icon, ink: Color, size: f32) {
    draw_icon(
        cx.backend,
        icon,
        area.origin + (area.size - Point2D::splat(size)) * 0.5,
        size,
        ink,
        1.8,
    );
}

pub(in crate::widgets::home_surface) fn paint_expand(
    surface: &HomeSurface<'_>,
    cx: &mut PaintCx<'_>,
    art: Rect,
    palette: StudioPalette,
) {
    if art.size.x < 40. || art.size.y < 40. {
        return;
    }
    let area = Rect::xywh(
        art.origin.x + art.size.x - 34.,
        art.origin.y + art.size.y - 34.,
        32.,
        32.,
    );
    let hovered = surface.state.hover == Some(HomeHit::Preview(Action::Open));
    cx.backend.fill_round_rect(
        area,
        9.,
        if hovered {
            palette.blue
        } else {
            palette.raised
        },
    );
    cx.backend.stroke_round_rect(
        area,
        9.,
        if hovered {
            palette.blue
        } else {
            palette.raised_line
        },
        1.,
    );
    glyph(
        cx,
        area,
        Icon::Maximize,
        if hovered { Color::WHITE } else { palette.link },
        16.,
    );
}

pub(in crate::widgets::home_surface) fn paint(
    surface: &HomeSurface<'_>,
    view: &ExamplePreview,
    cx: &mut PaintCx<'_>,
    viewport: Rect,
) {
    let palette = StudioPalette::for_mode(surface.ui.effective_theme_mode());
    let locale = surface.ui.locale;
    let layout = Layout::new(view, viewport);
    let panel = layout.panel;
    let stage = layout.stage;
    let top = Rect::xywh(
        panel.origin.x,
        panel.origin.y,
        panel.size.x,
        stage.origin.y - panel.origin.y,
    );
    let title =
        copy::task_copy(locale, view.family, surface.state.draft_for(view.family)).example_title;
    cx.backend.fill_rect(viewport, fade(Color::BLACK, 0.52));
    cx.backend
        .fill_drop_shadow(panel, 16., 24., fade(Color::BLACK, 0.22));
    cx.backend.fill_round_rect(panel, 16., palette.panel);
    cx.backend.fill_rect(stage, palette.segment_bg);
    let title_end = layout
        .buttons
        .iter()
        .filter(|(a, _)| matches!(a, Action::Use | Action::Close))
        .map(|(_, r)| r.origin.x)
        .fold(panel.origin.x + panel.size.x, f32::min);
    let title_rect = Rect::xywh(
        top.origin.x + 18.,
        top.origin.y,
        (title_end - top.origin.x - 26.).max(1.),
        top.size.y,
    );
    label(
        cx,
        title_rect,
        title,
        if panel.size.x < 500. { 14. } else { 17. },
        palette.ink,
        false,
    );
    cx.backend.save();
    cx.backend.clip_rect(stage);
    if let Some(scene) = scene(view) {
        if let Some(node) = scene
            .active_page()
            .and_then(|page| page.children.get(view.page))
        {
            let (origin, zoom, _) = layout.board(node.bounds, view);
            let page = Rect {
                origin,
                size: node.bounds.size * zoom,
            };
            cx.backend
                .fill_drop_shadow(page, 2., 14., fade(Color::BLACK, 0.18));
            cx.backend.fill_rect(page, Color::WHITE);
            cx.backend.clip_rect(page);
            paint_node(cx, node, origin - node.bounds.origin * zoom, zoom, stage);
        }
    } else if loading(view) {
        label(
            cx,
            stage,
            &format!("{}…", copy::home_str(locale, "home.preview.eyebrow")),
            14.,
            palette.muted,
            true,
        );
    }
    cx.backend.restore();
    if let Some(area) = layout.counter {
        label(
            cx,
            area,
            &format!("{} / {}", view.page + 1, layout.total),
            13.,
            palette.ink,
            true,
        );
        cx.backend.fill_rect(
            Rect::xywh(
                area.origin.x + area.size.x + 54.,
                area.origin.y + 12.,
                1.,
                18.,
            ),
            palette.divider,
        );
    }
    for &(action, rect) in &layout.buttons {
        let hit = HomeHit::Preview(action);
        let enabled = layout.enabled(view, action);
        let hover = enabled && surface.state.hover == Some(hit);
        let ink = if !enabled {
            fade(palette.muted, 0.38)
        } else if hover {
            palette.link
        } else {
            palette.ink
        };
        if hover {
            cx.backend.fill_round_rect(rect, 9., palette.blue_soft);
        }
        match action {
            Action::Previous => glyph(cx, rect, Icon::ChevronLeft, ink, 18.),
            Action::Next => glyph(cx, rect, Icon::ChevronRight, ink, 18.),
            Action::ZoomOut => glyph(cx, rect, Icon::Minus, ink, 18.),
            Action::ZoomIn => glyph(cx, rect, Icon::Plus, ink, 18.),
            Action::Close => glyph(cx, rect, Icon::Close, ink, 18.),
            Action::Fit => {
                let percent = format!("{:.0}%", view.zoom * 100.);
                let text = if hover || view.zoom == 1. {
                    copy::home_str(locale, "workspace.fit")
                } else {
                    &percent
                };
                label(cx, rect, text, 13., ink, true);
            }
            Action::Use | Action::Retry => {
                let key = if action == Action::Retry {
                    "common.retry"
                } else {
                    "home.preview.use"
                };
                cx.backend.fill_round_rect(
                    rect,
                    9.,
                    if hover {
                        palette.blue_hover
                    } else {
                        palette.blue
                    },
                );
                label(
                    cx,
                    rect,
                    copy::home_str(locale, key),
                    13.,
                    Color::WHITE,
                    true,
                );
            }
            _ => {}
        }
        if surface.state.key_focus == Some(hit) {
            paint_focus_ring(cx.backend, rect, 9., palette.blue);
        }
    }
}
