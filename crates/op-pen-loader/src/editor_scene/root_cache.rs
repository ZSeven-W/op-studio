use jian_ops_schema::node::PenNode;
use jian_scene::layout_scene::{SceneNode, ScenePage};
use op_editor_core::{ref_resolve::CanvasResolver, EditorState, PenNodeExt};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

struct Board {
    source: PenNode,
    scene: SceneNode,
    dependencies: BTreeSet<String>,
    ids: Vec<String>,
}

#[derive(Default)]
pub(crate) struct RootCache {
    boards: HashMap<String, Board>,
    targets: HashMap<String, Option<PenNode>>,
}

fn collect_ids(nodes: &[PenNode], ids: &mut Vec<String>) {
    for node in nodes {
        ids.push(node.base().id.clone());
        if let Some(children) = node.children_ref() {
            collect_ids(children, ids);
        }
    }
}

impl RootCache {
    pub fn clear(&mut self) {
        self.boards.clear();
        self.targets.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.boards.len()
    }

    pub fn rebuild(
        &mut self,
        state: &EditorState,
        roots: &[PenNode],
        page: &ScenePage,
    ) -> Option<Vec<SceneNode>> {
        if roots.iter().any(|node| matches!(node, PenNode::Ref(_))) {
            return None;
        }
        let has_refs = op_editor_core::ref_resolve::roots_have_refs(roots);
        let resolver = has_refs.then(|| CanvasResolver::new(state));
        let invalid: HashSet<_> = self
            .targets
            .iter()
            .filter_map(|(key, previous)| {
                let current = resolver.as_ref().and_then(|lookup| lookup.target(key));
                (current != previous.as_ref()).then_some(key.as_str())
            })
            .collect();
        let vars = crate::editor_state_var_table(state);
        let mut previous = std::mem::take(&mut self.boards);
        for root in roots {
            let id = &root.base().id;
            let reusable = previous.remove(id).filter(|entry| {
                entry.source == *root
                    && !entry
                        .dependencies
                        .iter()
                        .any(|key| invalid.contains(key.as_str()))
            });
            let board = if let Some(entry) = reusable {
                entry
            } else {
                let (mut nodes, dependencies) = match &resolver {
                    Some(lookup) => {
                        let (expanded, targets) = lookup.resolve(std::slice::from_ref(root));
                        (Cow::Owned(expanded), targets)
                    }
                    None => (Cow::Borrowed(std::slice::from_ref(root)), BTreeSet::new()),
                };
                if crate::table_default_snapshot::owned(&nodes) {
                    return None;
                }
                if op_editor_core::variables_resolve::roots_have_tokens(&nodes) {
                    op_editor_core::variables_resolve::resolve_roots_for_canvas(
                        nodes.to_mut(),
                        &state.doc,
                        &state.ui.variables.active_theme,
                    );
                }
                let mut ids = Vec::new();
                collect_ids(&nodes, &mut ids);
                let payload = crate::adapter::pen_roots_to_page_payload(
                    &page.id,
                    &page.name,
                    &nodes,
                    state.ui.active_page_index,
                    state.editor_ui.preserve_authored_geometry,
                );
                Board {
                    source: root.clone(),
                    scene: crate::layout_scene::node_payload_to_scene(
                        payload.children.first()?,
                        &vars,
                        1.0,
                    ),
                    dependencies,
                    ids,
                }
            };
            if self.boards.insert(id.clone(), board).is_some() {
                return None;
            }
        }
        let mut ids = HashSet::new();
        let mut needed = HashSet::new();
        for board in self.boards.values() {
            if !board.ids.iter().all(|id| ids.insert(id)) {
                return None;
            }
            needed.extend(board.dependencies.iter());
        }
        drop(invalid);
        self.targets.retain(|key, _| needed.contains(key));
        if let Some(lookup) = resolver {
            for key in needed {
                let current = lookup.target(key);
                if self.targets.get(key).map(Option::as_ref) != Some(current) {
                    self.targets.insert(key.clone(), current.cloned());
                }
            }
        }
        Some(
            roots
                .iter()
                .map(|root| self.boards[&root.base().id].scene.clone())
                .collect(),
        )
    }
}
