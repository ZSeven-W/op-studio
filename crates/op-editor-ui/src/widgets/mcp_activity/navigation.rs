use super::*;
use crate::layout_scene::LayoutScene;
use op_editor_core::mcp_activity::{Canvas, Flight};

pub fn activate(state: &mut EditorState, action: Action, now: u64) {
    let mut activity = std::mem::take(&mut state.editor_ui.mcp_activity);
    activity.menu = None;
    activity.hover = None;
    match action {
        Action::Locate | Action::Follow => {
            activity.stop();
            activity.stopped = false;
            activity.following = action == Action::Follow;
            activity.revision = state.document_revision();
            activity.locate = activity.target.is_some();
            if activity.following {
                activity
                    .original
                    .get_or_insert_with(|| Canvas::capture(state));
            }
            activity.expected = Some(Canvas::capture(state));
        }
        Action::Stop => activity.stop(),
        Action::Return => {
            activity.stop();
            activity.stopped = false;
            if let Some(mut saved) = activity.original.take() {
                if let Some(index) = saved.index(state) {
                    state.set_active_page(index);
                    saved.retain_valid_theme(state);
                    saved.install(state, index);
                }
            }
        }
        Action::Settings | Action::Agents => {
            use op_editor_core::agent_settings::AgentSettingsTab;
            let ui = &mut state.editor_ui;
            ui.agent_settings_open = true;
            ui.agent_settings.tab = if action == Action::Settings {
                AgentSettingsTab::Mcp
            } else {
                AgentSettingsTab::Agents
            };
            ui.agent_settings.scroll_y.offset = 0.;
            state.chat.blur_input(now);
        }
        Action::Dismiss => {
            activity.stop();
            activity.original = None;
            activity.stopped = false;
        }
        Action::Background => {}
    }
    state.editor_ui.mcp_activity = activity;
}

pub fn prepare(state: &mut EditorState, now: u64, dragging: bool) -> bool {
    let mut activity = std::mem::take(&mut state.editor_ui.mcp_activity);
    if activity.generation != state.document_generation() {
        return false;
    }
    let ui = &state.editor_ui;
    if activity.until <= now {
        activity.until = 0;
    }
    if activity.highlight.is_some_and(|(_, end)| now >= end) {
        activity.highlight = None;
        if !activity.following {
            activity.expected = None;
        }
    }
    if activity
        .original
        .as_ref()
        .is_some_and(|saved| saved.index(state).is_none())
    {
        activity.original = None;
    }
    if activity.fresh {
        activity.fresh = false;
        activity.until = now + 12_000;
    }
    if ui.agent_settings.mcp_shared_view {
        activity.stop();
        activity.stopped = false;
        activity.original = None;
    }
    let available = available(state);
    if !available {
        activity.menu = None;
    }
    let busy = !available
        || activity.menu.is_some()
        || dragging
        || ui.hint_pointer_down
        || state.ui.text_editing.is_some()
        || state.ui.layer_rename.is_some();
    let browsing = activity.expected.as_ref().is_some_and(|expected| {
        activity.revision != state.document_revision()
            || expected.viewport != state.viewport
            || expected.index(state) != Some(state.ui.active_page_index)
            || expected.tool != state.tool
            || expected.active_theme != state.ui.variables.active_theme
    });
    if browsing || busy {
        activity.flight = None;
        activity.highlight = None;
        if browsing {
            activity.revision = state.document_revision();
            activity.expected = activity.following.then(|| Canvas::capture(state));
        }
        if busy {
            activity.changed |= activity.locate || activity.due.is_some();
            activity.locate = false;
            activity.due = None;
            state.editor_ui.mcp_activity = activity;
            return false;
        }
    }
    if std::mem::take(&mut activity.changed) && activity.following {
        activity.due = Some((activity.last_move + 300).max(now));
    }
    let mut changed_page = false;
    if activity.locate || activity.due.is_some_and(|due| now >= due) {
        activity.due = None;
        activity.locate = false;
        if let Some(target) = &activity.target {
            let index = target.page_index(state);
            let roots = index.map(|index| {
                state
                    .doc
                    .pages
                    .as_ref()
                    .and_then(|pages| pages.get(index))
                    .map_or(state.doc.children.as_slice(), |page| {
                        page.children.as_slice()
                    })
            });
            if let Some(index) = index.filter(|_| {
                roots.is_some_and(|nodes| {
                    op_editor_core::walkers::find_node(nodes, &target.node).is_some()
                })
            }) {
                activity
                    .original
                    .get_or_insert_with(|| Canvas::capture(state));
                state.editor_ui.prototype.navigation = None;
                changed_page = state.ui.active_page_index != index;
                if changed_page {
                    state.set_active_page(index);
                }
                activity.locate = true;
                activity.flight = None;
                activity.highlight = None;
            } else {
                activity.target = None;
            }
        }
    }
    state.editor_ui.mcp_activity = activity;
    changed_page
}

pub fn advance(
    state: &mut EditorState,
    scene: &LayoutScene,
    canvas: Rect,
    now: u64,
    changed_page: bool,
) {
    let mut activity = std::mem::take(&mut state.editor_ui.mcp_activity);
    if std::mem::take(&mut activity.locate) {
        if let Some(target) = &activity.target {
            let pair = scene.active_page().and_then(|page| {
                page.children
                    .iter()
                    .find_map(|root| root.find(target.node.as_str()).map(|node| (root, node)))
            });
            if let Some((root, node)) = pair {
                let from = state.viewport;
                let board = root.aggregate_bounds();
                let element = node.aggregate_bounds();
                let fits = board.size.x * from.zoom < canvas.size.x - 80.
                    && board.size.y * from.zoom < canvas.size.y - 120.;
                let focus = if fits { board } else { element };
                let center = focus.origin + focus.size * 0.5;
                let screen = element.origin * from.zoom + Point2D::new(from.pan_x, from.pan_y);
                let end = screen + element.size * from.zoom;
                let visible = screen.x >= 24.
                    && screen.y >= 64.
                    && end.x <= canvas.size.x - 24.
                    && end.y <= canvas.size.y - 24.;
                let to = Viewport {
                    pan_x: canvas.size.x * 0.5 - center.x * from.zoom,
                    pan_y: canvas.size.y * 0.5 + 18. - center.y * from.zoom,
                    ..from
                };
                if (changed_page || !activity.following || !visible)
                    && to.pan_x.is_finite()
                    && to.pan_y.is_finite()
                {
                    if state.editor_ui.reduced_motion || changed_page {
                        state.viewport = to;
                    } else if from != to {
                        activity.flight = Some(Flight {
                            from,
                            to,
                            start: now,
                        });
                    }
                }
                activity.highlight = Some((
                    [
                        element.origin.x,
                        element.origin.y,
                        element.size.x,
                        element.size.y,
                    ],
                    now + 1400,
                ));
                activity.last_move = now;
                activity.expected = Some(Canvas::capture(state));
            }
        }
    }
    if let Some(flight) = activity.flight.take() {
        let progress = (now.saturating_sub(flight.start) as f32 / 240.).min(1.);
        let blend = progress * progress * (3. - 2. * progress);
        state.viewport.pan_x = flight.from.pan_x + (flight.to.pan_x - flight.from.pan_x) * blend;
        state.viewport.pan_y = flight.from.pan_y + (flight.to.pan_y - flight.from.pan_y) * blend;
        if progress < 1. {
            activity.flight = Some(flight);
        } else {
            state.viewport = flight.to;
        }
        if let Some(expected) = &mut activity.expected {
            expected.viewport = state.viewport;
        }
    }
    state.editor_ui.mcp_activity = activity;
}
