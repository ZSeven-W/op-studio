use crate::{EditorState, NodeId, SelectionState, Tool, Viewport};
use std::collections::BTreeMap;
mod target;
pub use target::PendingTarget;

#[derive(Debug, Clone, PartialEq)]
pub struct Canvas {
    pub page: Option<String>,
    pub selection: SelectionState,
    pub tool: Tool,
    pub viewport: Viewport,
    pub active_theme: BTreeMap<String, String>,
}

impl Canvas {
    pub fn capture(state: &EditorState) -> Self {
        Self {
            page: state
                .doc
                .pages
                .as_ref()
                .and_then(|pages| pages.get(state.ui.active_page_index))
                .map(|page| page.id.clone()),
            selection: state.selection.clone(),
            tool: state.tool,
            viewport: state.viewport,
            active_theme: state.ui.variables.active_theme.clone(),
        }
    }

    pub fn index(&self, state: &EditorState) -> Option<usize> {
        match &self.page {
            Some(id) => state
                .doc
                .pages
                .as_ref()?
                .iter()
                .position(|page| &page.id == id),
            None => Some(0),
        }
    }

    pub fn retain_valid_theme(&mut self, state: &EditorState) {
        let declared = state.doc.themes.as_ref();
        self.active_theme.retain(|axis, value| {
            declared
                .and_then(|themes| themes.get(axis))
                .is_some_and(|values| values.contains(value))
        });
    }

    pub fn install(&self, state: &mut EditorState, index: usize) {
        state
            .ui
            .variables
            .active_theme
            .clone_from(&self.active_theme);
        state.ui.active_page_index = index;
        state.viewport = self.viewport;
        state.tool = self.tool;
        state.selection.clone_from(&self.selection);
        if !self.selection.is_empty() {
            let found = crate::node_batch::find_nodes(state.active_children(), &self.selection.set);
            if found.iter().any(Option::is_none) {
                state.selection.set = self
                    .selection
                    .set
                    .iter()
                    .zip(found)
                    .filter_map(|(id, node)| node.map(|_| id.clone()))
                    .collect();
                state.selection.anchor =
                    state.selection.set.last().cloned().unwrap_or(NodeId::NONE);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub page: Option<String>,
    pub node: NodeId,
    pub label: String,
}

impl Target {
    pub fn page_index(&self, state: &EditorState) -> Option<usize> {
        match &self.page {
            Some(id) => state
                .doc
                .pages
                .as_ref()?
                .iter()
                .position(|page| &page.id == id),
            None => Some(0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Locate,
    Follow,
    Stop,
    Return,
    Settings,
    Agents,
    Dismiss,
    Background,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub from: Viewport,
    pub to: Viewport,
    pub start: u64,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Activity {
    pub target: Option<Target>,
    pub menu: Option<f32>,
    pub hover: Option<Action>,
    pub following: bool,
    pub original: Option<Canvas>,
    pub fresh: bool,
    pub changed: bool,
    pub has_edits: bool,
    pub until: u64,
    pub stopped: bool,
    pub last_move: u64,
    pub due: Option<u64>,
    pub locate: bool,
    pub flight: Option<Flight>,
    pub expected: Option<Canvas>,
    pub highlight: Option<([f32; 4], u64)>,
    pub generation: u64,
    pub revision: u64,
}

impl Activity {
    pub fn stop(&mut self) {
        self.stopped |= self.following;
        self.following = false;
        self.until = 0;
        self.flight = None;
        self.expected = None;
        self.due = None;
        self.changed = false;
        self.locate = false;
        self.highlight = None;
    }

    pub fn deadline(&self, now: u64) -> Option<u64> {
        let animation = self.flight.is_some() || self.fresh || self.locate;
        [
            animation.then_some(now.saturating_add(16)),
            self.due,
            self.highlight.map(|(_, end)| end),
            (self.until != 0).then_some(self.until),
        ]
        .into_iter()
        .flatten()
        .min()
        .map(|time| time.max(now.saturating_add(1)))
    }
}

impl EditorState {
    pub fn record_mcp_edit(&mut self, target: Option<Target>) {
        let generation = self.document_generation();
        let revision = self.document_revision();
        let activity = &mut self.editor_ui.mcp_activity;
        if activity.generation != generation {
            *activity = Activity::default();
        }
        activity.generation = generation;
        activity.has_edits = true;
        activity.fresh = true;
        activity.revision = revision;
        if target.is_some() {
            activity.changed = true;
            activity.target = target;
        }
    }
}
