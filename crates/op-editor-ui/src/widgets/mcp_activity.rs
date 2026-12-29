use super::{
    draw_icon,
    editor_state_ext::{theme_for, translate},
    host_canvas_geometry::canvas_rect,
    text_metrics, Icon,
};
use crate::{Color, Point2D, Rect, RenderBackend, TextLayout};
use op_editor_core::{mcp_activity::Action, EditorState, Viewport};
mod navigation;
pub use navigation::{activate, advance, prepare};

pub fn available(state: &EditorState) -> bool {
    let ui = &state.editor_ui;
    !ui.touch_chrome()
        && !ui.home.visible
        && !ui.workspace.visible
        && !ui.preview.mode
        && !ui.agent_settings_open
        && !ui.login_modal_open
        && !ui.export_dialog_open
        && !ui.figma_import_open
        && !ui.missing_fonts_modal_open
        && state.page_nav.dialog.is_none()
        && state.find.is_none()
        && !ui.variables_panel_open
        && !ui.collab.panel.open
        && !ui.account_menu_open
        && !ui.file_menu_open
        && !ui.import_menu_open
        && !ui.export_quick_menu_open
}

pub fn open(state: &mut EditorState, anchor: f32, now: u64) -> bool {
    let ui = &state.editor_ui;
    if !available(state) || !(ui.agent_settings.mcp_server.running || ui.mcp_activity.has_edits) {
        return false;
    }
    let generation = state.document_generation();
    let activity = &mut state.editor_ui.mcp_activity;
    activity.generation = generation;
    activity.menu = Some(anchor);
    activity.hover = None;
    state.chat.blur_input(now);
    true
}

struct Panel {
    bounds: Rect,
    label: Rect,
    actions: Vec<(Action, Rect)>,
    menu: bool,
}

fn panel(state: &EditorState, width: f32, height: f32) -> Option<Panel> {
    let ui = &state.editor_ui;
    let activity = &ui.mcp_activity;
    let anchor = activity.menu;
    let returning = activity.original.is_some();
    let shared = ui.agent_settings.mcp_shared_view;
    if anchor.is_none()
        && (shared
            || (!activity.following && !activity.stopped && !returning && activity.until == 0))
    {
        return None;
    }
    if !available(state) {
        return None;
    }
    let mut actions = Vec::new();
    let can_locate = activity.target.is_some();
    let follow = if activity.following {
        Action::Stop
    } else {
        Action::Follow
    };
    if let Some(anchor) = anchor {
        let size = (width - 16.).clamp(1., 336.);
        let left = (anchor - size * 0.5).clamp(8., (width - size - 8.).max(8.));
        let top = 46.;
        let mut row = top + 68.;
        if !shared {
            let span = (size - 30.) / 2.;
            if can_locate && !activity.following {
                actions.push((Action::Locate, Rect::xywh(left + 12., row, span, 32.)));
            }
            let start = if can_locate && !activity.following {
                span + 6.
            } else {
                0.
            };
            actions.push((
                follow,
                Rect::xywh(left + 12. + start, row, size - 24. - start, 32.),
            ));
            row += 38.;
            if returning {
                actions.push((Action::Return, Rect::xywh(left + 12., row, size - 24., 30.)));
                row += 36.;
            }
        }
        actions.push((
            Action::Settings,
            Rect::xywh(left + 12., row, size - 24., 32.),
        ));
        row += 38.;
        actions.push((Action::Agents, Rect::xywh(left + 12., row, size - 24., 32.)));
        return Some(Panel {
            bounds: Rect::xywh(left, top, size, row - top + 42.),
            label: Rect::xywh(left + 16., top + 33., size - 32., 22.),
            actions,
            menu: true,
        });
    }
    let canvas = canvas_rect(state, width, height);
    let following = activity.following;
    let recent = activity.until != 0;
    let size = (canvas.size.x - 100.).min(if following || recent { 508. } else { 410. });
    if size < 226. || canvas.size.y < 100. {
        return None;
    }
    let left = canvas.origin.x + (canvas.size.x - size) * 0.5 + 24.;
    let top = canvas.origin.y + 14.;
    let mut right = left + size - 6.;
    let mut push = |action, span| {
        right -= span;
        actions.push((action, Rect::xywh(right, top + 6., span, 28.)));
        right -= 4.;
    };
    if !following {
        push(Action::Dismiss, 26.);
    }
    if following || recent || activity.stopped {
        push(
            follow,
            if following || activity.stopped {
                84.
            } else {
                70.
            },
        );
    }
    if returning {
        push(Action::Return, if size < 335. { 70. } else { 106. });
    } else if recent && can_locate && size >= 265. {
        push(Action::Locate, 104.);
    }
    Some(Panel {
        bounds: Rect::xywh(left, top, size, 40.),
        label: Rect::xywh(left + 34., top + 10., (right - left - 38.).max(0.), 20.),
        actions,
        menu: false,
    })
}

pub fn hit(state: &EditorState, point: Point2D, width: f32, height: f32) -> Option<Action> {
    let panel = panel(state, width, height)?;
    if !panel.bounds.contains(point) {
        return None;
    }
    Some(
        panel
            .actions
            .into_iter()
            .find(|(_, rect)| rect.contains(point))
            .map_or(Action::Background, |(action, _)| action),
    )
}

pub fn hover(state: &mut EditorState, point: Point2D, width: f32, height: f32) -> bool {
    let hit = hit(state, point, width, height);
    let ui = &mut state.editor_ui;
    let changed = ui.mcp_activity.hover != hit;
    ui.mcp_activity.hover = hit;
    if hit.is_some() || ui.mcp_activity.menu.is_some() {
        ui.control_hint = None;
        ui.topbar_button_hover = None;
        return true;
    }
    changed
}

pub fn press(state: &mut EditorState, point: Point2D, width: f32, height: f32, now: u64) -> bool {
    if let Some(action) = hit(state, point, width, height) {
        if action != Action::Background {
            activate(state, action, now);
        }
        return true;
    }
    if state.editor_ui.mcp_activity.menu.take().is_some() {
        return true;
    }
    false
}

pub fn escape(state: &mut EditorState) -> bool {
    let activity = &mut state.editor_ui.mcp_activity;
    if activity.menu.take().is_some() {
        return true;
    }
    if activity.following || activity.flight.is_some() {
        activity.stop();
        return true;
    }
    false
}

fn text(frame: &mut dyn RenderBackend, area: Rect, label: &str, color: Color, center: bool) {
    if area.size.x < 12. {
        return;
    }
    let fitted = text_metrics::fit_chrome(frame, label, area.size.x - 4., 13.);
    let offset = if center {
        (area.size.x - text_metrics::measure_chrome(frame, &fitted, 13.)) * 0.5
    } else {
        0.
    };
    let run = TextLayout::single_run(&fitted, "system-ui", 13., color.to_jian(), Point2D::ZERO);
    frame.draw_text(
        &run,
        Point2D::new(
            area.origin.x + offset,
            area.origin.y + area.size.y * 0.5 + 4.,
        ),
    );
}

pub fn paint(state: &EditorState, frame: &mut dyn RenderBackend, width: f32, height: f32) {
    let ui = &state.editor_ui;
    let activity = &ui.mcp_activity;
    let Some(panel) = panel(state, width, height) else {
        return;
    };
    let theme = theme_for(ui);
    let accent = theme.primary;
    let origin = panel.bounds.origin;
    let border = if activity.following {
        accent
    } else {
        theme.border
    };
    frame.fill_round_rect(panel.bounds, 11., theme.popover);
    frame.stroke_round_rect(panel.bounds, 11., border, 1.);
    let title = if ui.agent_settings.mcp_shared_view {
        "settings.mcp.sharedView"
    } else if activity.following {
        "mcp.following"
    } else if activity.stopped {
        "mcp.stopped"
    } else if activity.until != 0 {
        "mcp.edited"
    } else {
        "mcp.activity"
    };
    let detail = activity
        .target
        .as_ref()
        .map(|target| target.label.as_str())
        .unwrap_or_else(|| {
            translate(
                ui,
                if activity.has_edits {
                    "mcp.noTarget"
                } else {
                    "mcp.waiting"
                },
            )
        });
    if panel.menu {
        frame.fill_round_rect(
            Rect::xywh(origin.x + 16., origin.y + 19., 8., 8.),
            4.,
            accent,
        );
        text(
            frame,
            Rect::xywh(
                origin.x + 32.,
                origin.y + 12.,
                panel.bounds.size.x - 44.,
                22.,
            ),
            translate(ui, title),
            theme.foreground,
            false,
        );
        text(frame, panel.label, detail, theme.muted_foreground, false);
    } else {
        draw_icon(
            frame,
            Icon::Eye,
            origin + Point2D::new(11., 12.),
            16.,
            accent,
            2.,
        );
        let label = if activity.following {
            format!("{} · {}", translate(ui, title), detail)
        } else if activity.stopped {
            translate(ui, title).to_owned()
        } else {
            format!("MCP · {detail}")
        };
        text(frame, panel.label, &label, theme.foreground, false);
    }
    for (action, rect) in panel.actions {
        let primary = matches!(action, Action::Follow | Action::Stop);
        let hovered = activity.hover == Some(action);
        if primary {
            frame.fill_round_rect(rect, 7., accent);
        } else if action != Action::Dismiss {
            frame.fill_round_rect(rect, 7., theme.muted);
        }
        if hovered {
            frame.fill_round_rect(
                rect,
                7.,
                Color {
                    a: 0.14,
                    ..theme.foreground
                },
            );
            frame.stroke_round_rect(rect, 7., accent, 1.);
        }
        let label = match action {
            Action::Locate if panel.menu => "mcp.locate",
            Action::Locate => "mcp.result",
            Action::Follow if activity.stopped => "mcp.resume",
            Action::Follow => "mcp.follow",
            Action::Stop => "mcp.stop",
            Action::Return => "mcp.return",
            Action::Settings => "mcp.settings",
            Action::Agents => "settings.tab.agents",
            Action::Dismiss => {
                draw_icon(
                    frame,
                    Icon::Close,
                    rect.origin + Point2D::new(6., 7.),
                    14.,
                    theme.muted_foreground,
                    2.,
                );
                continue;
            }
            Action::Background => continue,
        };
        text(
            frame,
            rect,
            translate(ui, label),
            if primary {
                theme.primary_foreground
            } else {
                theme.foreground
            },
            true,
        );
    }
}

pub fn highlight(state: &EditorState, frame: &mut dyn RenderBackend, canvas: Rect) {
    let Some(([left, top, width, height], _)) = state.editor_ui.mcp_activity.highlight else {
        return;
    };
    let view = state.viewport;
    let origin = Point2D::new(left * view.zoom + view.pan_x, top * view.zoom + view.pan_y);
    let start = origin.max(Point2D::splat(4.));
    let end =
        (origin + Point2D::new(width, height) * view.zoom).min(canvas.size - Point2D::splat(4.));
    if end.x <= start.x || end.y <= start.y {
        return;
    }
    let rect = Rect {
        origin: canvas.origin + start,
        size: end - start,
    };
    let color = theme_for(&state.editor_ui).primary;
    frame.stroke_round_rect(rect, 6., Color { a: 0.24, ..color }, 7.);
    frame.stroke_round_rect(rect, 6., color, 2.);
}
