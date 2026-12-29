//! Page and selection semantics for the editor's prototype player.
use crate::session::{PreviewSession, ResetSeed};
use crate::{MotionPreference, PreviewEnterError, EDITOR_PREVIEW_CAPABILITIES};
use jian_core::layout::measure::MeasureBackend;
use jian_ops_schema::{node::PenNode, PenDocument};
use op_editor_core::{EditorState, PenNodeExt};
use std::{collections::HashSet, rc::Rc};

#[derive(Clone)]
pub(crate) struct EditorPage {
    selected_board: Option<String>,
}

#[derive(Default)]
pub(crate) struct PageScreens {
    pub(crate) entries: Vec<(String, String)>,
    start: usize,
}

impl PreviewSession {
    /// Editor previews start at the selection. Standalone players keep the
    /// document's published entry route and slides use their own board index.
    pub fn enter_from_editor(
        state: &EditorState,
        canvas_size: (f32, f32),
        preserve_authored_geometry: bool,
        presenting: bool,
        measure: Rc<dyn MeasureBackend>,
        host_motion_preference: MotionPreference,
        now_ms: u64,
    ) -> Result<Self, PreviewEnterError> {
        let seed = ResetSeed {
            document: state.doc.clone().into_inner(),
            canvas_size,
            active_theme: state.ui.variables.active_theme.clone(),
            active_page_index: state.ui.active_page_index,
            editor_page: (!presenting).then(|| EditorPage {
                selected_board: selected_board(state),
            }),
            preserve_authored_geometry,
            presenting,
            measure,
            host_capabilities: EDITOR_PREVIEW_CAPABILITIES,
            host_motion_preference,
        };
        Self::build(seed, now_ms)
    }
}

fn selected_board(state: &EditorState) -> Option<String> {
    let (first, rest) = state.selection.set.split_first()?;
    let root = state.page_root_index(first)?;
    if rest
        .iter()
        .any(|id| state.page_root_index(id) != Some(root))
    {
        return None;
    }
    Some(state.active_children().get(root)?.id_str().to_owned())
}

impl EditorPage {
    /// Resolve component references before narrowing the document: a master
    /// can live on another page. Only the preview copy gets temporary routes.
    pub(crate) fn prepare(&self, doc: &mut PenDocument, page: usize) -> PageScreens {
        if let Some(mut pages) = doc.pages.take().filter(|pages| !pages.is_empty()) {
            let index = page.min(pages.len() - 1);
            doc.children = pages.swap_remove(index).children;
        }
        if let [PenNode::Frame(frame)] = doc.children.as_slice() {
            if frame.screen.is_none() {
                // A lone ordinary frame already fills the workbench preview.
                return PageScreens::default();
            }
        }
        // Reserve every authored path first, including paths of later boards.
        // A copied board can repeat a path. Keep its original target intact.
        let mut used = HashSet::new();
        let mut boards = Vec::new();
        for node in &mut doc.children {
            if let PenNode::Frame(frame) = node {
                if let Some(path) = &frame.screen {
                    if !path.starts_with('/') || !used.insert(path.clone()) {
                        frame.screen = None;
                    }
                }
                boards.push(frame);
            }
        }
        let mut serial = 0;
        let mut screens = PageScreens::default();
        for frame in boards {
            if self.selected_board.as_ref() == Some(&frame.base.id) {
                screens.start = screens.entries.len();
            }
            let path = frame.screen.get_or_insert_with(|| {
                if screens.entries.is_empty() && used.insert("/".to_owned()) {
                    return "/".to_owned();
                }
                loop {
                    serial += 1;
                    let path = format!("/__preview/{serial}");
                    if used.insert(path.clone()) {
                        return path;
                    }
                }
            });
            let label = frame
                .base
                .name
                .as_ref()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(&frame.base.id);
            screens.entries.push((path.clone(), label.clone()));
        }
        screens
    }
}

impl PageScreens {
    /// Jian mounts pages[0]. Move the entry before building the runtime and
    /// cache, keeping the strip in design order and starting with empty history.
    pub(crate) fn set_entry(&self, doc: &mut PenDocument) {
        let (Some(pages), Some(routes)) = (&mut doc.pages, &mut doc.routes) else {
            return;
        };
        let Some((entry, _)) = self.entries.get(self.start) else {
            return;
        };
        let Some(target) = routes.routes.get(entry) else {
            return;
        };
        if let Some(index) = pages.iter().position(|page| page.id == target.page_id) {
            routes.entry.clone_from(entry);
            pages.swap(0, index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prototype_entry_uses_page_order_even_when_home_is_later_and_routes_repeat() {
        let doc = jian_ops_schema::load_str(
            r#"{"version":"1.1","children":[
            {"type":"frame","id":"first","width":320,"height":480},
            {"type":"frame","id":"home","screen":"/","width":320,"height":480},
            {"type":"frame","id":"copy","screen":"/","width":320,"height":480},
            {"type":"frame","id":"last","screen":"/__preview/1","width":320,"height":480}
        ]}"#,
        )
        .unwrap()
        .value;
        let state = EditorState::from_document(doc);
        let mut session = PreviewSession::enter_from_editor(
            &state,
            (1024., 768.),
            false,
            false,
            op_pen_loader::layout_measure_backend(),
            MotionPreference::Full,
            0,
        )
        .unwrap();
        assert_eq!(session.framed_root().unwrap().0, "first");
        assert_eq!(session.screen_labels(), ["first", "home", "copy", "last"]);
        let entries = session.screen_switcher_entries();
        assert_eq!(entries[1].0, "/");
        assert_eq!(entries[3].0, "/__preview/1");
        for (index, (path, label)) in entries.iter().enumerate().skip(1) {
            session.navigate_to_screen(path);
            assert!(session.reconcile(index as u64 * 1000).switched);
            assert_eq!(&session.framed_root().unwrap().0, label);
        }
    }
}
