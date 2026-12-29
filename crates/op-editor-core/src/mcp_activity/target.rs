use super::*;
use crate::{
    command_apply::command_page_index, pen_node_ext::PenNodeExt, walkers, EditorCommand as Command,
};
use jian_ops_schema::node::PenNode;
use std::collections::HashSet;

pub struct PendingTarget {
    page: Option<String>,
    node: Option<NodeId>,
    existing: HashSet<String>,
}

fn roots(state: &EditorState, index: usize) -> &[PenNode] {
    state
        .doc
        .pages
        .as_ref()
        .and_then(|pages| pages.get(index))
        .map_or(&state.doc.children, |page| &page.children)
}

impl PendingTarget {
    pub fn inspect(state: &EditorState, command: &Command) -> Option<Self> {
        use Command::*;
        let (page, node) = match command {
            Batch { commands } => {
                return commands
                    .iter()
                    .rev()
                    .find_map(|item| Self::inspect(state, item))
            }
            UpdateNode {
                page_id, node_id, ..
            }
            | PatchNodeData {
                page_id, node_id, ..
            }
            | MoveNode {
                page_id, node_id, ..
            }
            | ReplaceNode {
                page_id, node_id, ..
            }
            | ReplaceSubtree {
                page_id, node_id, ..
            } => (page_id.as_deref(), Some(node_id.clone())),
            InsertAuthoredSubtree { page_id, nodes, .. }
            | InsertAuthoredSubtreePreservingRoots { page_id, nodes, .. } => (
                page_id.as_deref(),
                Some(NodeId::new(nodes.last()?.id_str())),
            ),
            InsertSubtree {
                page_id, parent_id, ..
            }
            | InsertNode {
                page_id,
                target_parent: parent_id,
                ..
            }
            | CopyNode {
                page_id,
                target_parent: parent_id,
                ..
            } => (
                page_id.as_deref(),
                parent_id.is_real().then(|| parent_id.clone()),
            ),
            BatchInsert { page_id, .. } => (page_id.as_deref(), None),
            SetNodeFlag { node_id, .. }
            | SetNodeFlip { node_id, .. }
            | SetEllipseArc { node_id, .. }
            | AddNodeEffect { node_id, .. }
            | RemoveNodeEffect { node_id, .. }
            | SetEffectParam { node_id, .. }
            | SetEffectColor { node_id, .. }
            | SetNodeRotation { node_id, .. }
            | SetNodeText { node_id, .. }
            | SetNodeCornerRadius { node_id, .. }
            | SetNodeFontSize { node_id, .. }
            | SetNodeFontWeight { node_id, .. }
            | SetNodeStrokeHex { node_id, .. }
            | SetNodeStrokeWidth { node_id, .. }
            | SetNodeStrokeSideWidth { node_id, .. } => (None, Some(node_id.clone())),
            AlignSelected { .. } | NudgeSelected { .. } | ReorderSelected { .. } => {
                (None, Some(state.selection.anchor.clone()))
            }
            _ => return None,
        };
        let index = command_page_index(state, page)?;
        let page = state
            .doc
            .pages
            .as_ref()
            .and_then(|pages| pages.get(index))
            .map(|page| page.id.clone());
        let existing = if node.is_none() {
            roots(state, index)
                .iter()
                .map(|root| root.id_str().to_owned())
                .collect()
        } else {
            HashSet::new()
        };
        Some(Self {
            page,
            node,
            existing,
        })
    }

    pub fn resolve(self, state: &EditorState) -> Option<Target> {
        let index = match &self.page {
            Some(id) => state
                .doc
                .pages
                .as_ref()?
                .iter()
                .position(|page| page.id == *id)?,
            None => 0,
        };
        let children = roots(state, index);
        let node = match self.node {
            Some(node) => node,
            None => NodeId::new(
                children
                    .iter()
                    .rev()
                    .find(|root| !self.existing.contains(root.id_str()))?
                    .id_str(),
            ),
        };
        let board = children
            .iter()
            .find(|root| walkers::descendant_contains(root, &node))?;
        let name = board
            .base()
            .name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(board.id_str());
        let label = state
            .doc
            .pages
            .as_ref()
            .and_then(|pages| pages.get(index))
            .map_or_else(
                || name.to_string(),
                |page| format!("{}  /  {}", page.name, name),
            );
        Some(Target {
            page: self.page,
            node,
            label,
        })
    }
}
