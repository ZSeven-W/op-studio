use super::*;
use op_editor_core::{mcp_activity::Canvas, tracked_doc::PageKey, SelectionState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    User,
    Agent,
    AgentPage(PageKey),
}

impl Source {
    pub(super) fn for_write(snapshot: &EditorState) -> Self {
        if snapshot.editor_ui.agent_settings.mcp_shared_view {
            return Self::Agent;
        }
        snapshot
            .doc
            .page_key(snapshot.ui.active_page_index)
            .map_or(Self::Agent, Self::AgentPage)
    }
}

#[derive(Default)]
pub(super) struct LiveView {
    identity: Option<(u64, u64)>,
    agent: Option<Canvas>,
}

pub(super) fn edit<ResultValue>(
    agent: &mut Canvas,
    state: &mut EditorState,
    switching: bool,
    redo: bool,
    apply: impl FnOnce(&mut EditorState) -> ResultValue,
) -> Option<(ResultValue, bool)> {
    let mut user = Canvas::capture(state);
    let user_index = state.ui.active_page_index;
    let index = match agent.index(state) {
        Some(index) => index,
        None if switching => {
            agent.selection = SelectionState::empty();
            user_index
        }
        None => return None,
    };
    let pushes = state.undo_history_token().push_count();
    let future_len = state.history.future.len();
    let page_nav = std::mem::take(&mut state.page_nav);
    let cad = state.cad.take();
    let stage = std::mem::take(&mut state.editor_ui.stage);
    let image_panel = std::mem::take(&mut state.editor_ui.image_panel);
    let crop = state.editor_ui.image_crop_editing.take();
    agent.install(state, index);
    let result = apply(state);
    if switching || agent.index(state).is_some() {
        *agent = Canvas::capture(state);
    }
    let new_past = state
        .undo_history_token()
        .push_count()
        .saturating_sub(pushes) as usize
        + usize::from(redo && state.history.future.len() < future_len);
    let new_future = state.history.future.len().saturating_sub(future_len);
    for entry in state
        .history
        .past
        .iter_mut()
        .rev()
        .take(new_past)
        .chain(state.history.future.iter_mut().rev().take(new_future))
    {
        entry.active_page_index = user_index;
        entry.selection.clone_from(&user.selection);
        entry.cad_viewport = cad.as_ref().map(|_| user.viewport);
    }
    state.page_nav = page_nav;
    state.editor_ui.stage = stage;
    state.editor_ui.image_panel = image_panel;
    user.retain_valid_theme(state);
    if let Some(active) = user.index(state) {
        user.install(state, active);
        state.cad = cad;
        if state.selection == user.selection {
            state.editor_ui.image_crop_editing = crop;
        } else {
            state.editor_ui.image_panel.close_popovers();
        }
    } else {
        state.ui.active_page_index = user_index.min(state.page_count().saturating_sub(1));
        state.cad = None;
        state.clear_selection();
        state.tool = user.tool;
        state.viewport = user.viewport;
        state.ui.variables.active_theme = user.active_theme;
    }
    Some((
        result,
        agent.index(state) == Some(state.ui.active_page_index),
    ))
}

impl LiveView {
    pub(super) fn current(
        &mut self,
        state: &EditorState,
        epoch: u64,
        source: Source,
    ) -> Option<&mut Canvas> {
        let identity = (epoch, state.document_generation());
        if self.identity != Some(identity) || state.editor_ui.agent_settings.mcp_shared_view {
            self.agent = None;
            self.identity = Some(identity);
        }
        if source == Source::User || state.editor_ui.agent_settings.mcp_shared_view {
            return None;
        }
        let agent = self.agent.get_or_insert_with(|| Canvas::capture(state));
        agent.retain_valid_theme(state);
        Some(agent)
    }

    pub(super) fn snapshot(
        &mut self,
        state: &mut EditorState,
        epoch: u64,
        source: Source,
    ) -> Option<EditorState> {
        let view = self.current(state, epoch, source);
        let mut snapshot = op_editor_core::request_snapshot::narrowed_snapshot(state);
        if let Some(view) = view {
            let index = view.index(state)?;
            view.install(&mut snapshot, index);
            snapshot.cad = None;
        }
        Some(snapshot)
    }

    pub(super) fn pages(&mut self, state: &EditorState, epoch: u64) -> op_mcp::ListPages {
        let mut pages = op_mcp::list_pages_snapshot(state);
        if let Some(view) = self.current(state, epoch, Source::Agent) {
            pages.active_page_index = view.index(state).unwrap_or(pages.page_count);
        }
        pages
    }
}
