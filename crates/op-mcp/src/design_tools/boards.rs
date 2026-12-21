//! Use the same resolved absolute scene geometry as snapshot_layout. Raw
//! authored offsets miss auto-layout, nested groups and fill_container.
use super::Args;
use crate::tools::{kind_label, list_variables_snapshot};
use jian_ops_schema::node::PenNode;
use jian_scene::layout_scene::{NodeKind, SceneFillType, SceneNode};
use op_editor_core::{EditorState, PenNodeExt};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Board {
    pub id: String,
    pub page_id: String,
    pub name: String,
    origin_px: [f32; 2],
    pub width: f32,
    pub height: f32,
    pub layers: Vec<Layer>,
    targets: [Value; 2],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Layer {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(skip)]
    pub image_fill: bool,
    #[serde(skip)]
    pub line_height: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    parent_id: Option<String>,
    depth: usize,
    pub bounds_px: [f32; 4],
    bbox: [f32; 4],
    interactive: bool,
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub font_size: f32,
    font_weight: u16,
}

fn target(w: f32, h: f32, width: f32, height: f32, aspect: &str) -> Value {
    let scale = (width / w).min(height * 0.85 / h);
    json!({"aspect":aspect,"width":width,"height":height,"fit":"contain",
        "scale":scale,"offsetPx":[(width-w*scale)/2.0,(height*0.85-h*scale)/2.0],
        "subtitleSafeArea":[0.05,0.85,0.9,0.1]})
}

type Nodes<'a> = BTreeMap<&'a str, &'a PenNode>;

fn index<'a>(nodes: &'a [PenNode], out: &mut Nodes<'a>) {
    for n in nodes {
        out.insert(n.id_str(), n);
        if let Some(children) = n.children() {
            index(children, out);
        }
    }
}

fn normalized(start: f32, size: f32, limit: f32) -> (f32, f32) {
    let lo = (start / limit).clamp(0., 1.);
    let hi = ((start + size) / limit).clamp(lo, 1.);
    (lo, hi - lo)
}

#[derive(PartialEq, Eq)]
pub(super) enum TextRole {
    Headline,
    Subtitle,
}

/// Prefer a recognized authored role over a localized layer name.
pub(super) fn text_role(layer: &Layer) -> Option<TextRole> {
    let name = layer
        .role
        .as_deref()
        .filter(|role| matches!(*role, "title" | "headline" | "subtitle" | "subhead"))
        .unwrap_or(&layer.name)
        .to_lowercase();
    if ["subtitle", "subhead", "副标", "说明"]
        .iter()
        .any(|s| name.contains(s))
    {
        Some(TextRole::Subtitle)
    } else if ["headline", "title", "主标", "标题"]
        .iter()
        .any(|s| name.contains(s))
    {
        Some(TextRole::Headline)
    } else {
        None
    }
}

fn visible(node: &SceneNode, nodes: &Nodes<'_>) -> bool {
    node.opacity > 0.
        && node.composite_opacity > 0.
        && nodes
            .get(node.id.as_str())
            .is_none_or(|n| n.base().visible != Some(false))
}

fn find_visible<'a>(node: &'a SceneNode, nodes: &Nodes<'_>, id: &str) -> Option<&'a SceneNode> {
    if !visible(node, nodes) {
        return None;
    }
    if node.id == id {
        return Some(node);
    }
    node.visible_children()
        .iter()
        .find_map(|child| find_visible(child, nodes, id))
}

impl Board {
    fn push(
        &mut self,
        node: &SceneNode,
        nodes: &Nodes<'_>,
        origin: [f32; 2],
        parent: Option<&str>,
        depth: usize,
    ) {
        let source = nodes.get(node.id.as_str()).copied();
        if !visible(node, nodes) {
            return;
        }
        let r = node.aggregate_bounds();
        let x = r.origin.x - origin[0];
        let y = r.origin.y - origin[1];
        let (left, w) = normalized(x, r.size.x, self.width);
        let (top, h) = normalized(y, r.size.y, self.height);
        let fill = node.fill.map(|c| {
            let [r, g, b, a] = [c.r, c.g, c.b, c.a].map(|v| (v.clamp(0., 1.) * 255.).round() as u8);
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        });
        let kind = source
            .map(kind_label)
            .map(str::to_owned)
            .unwrap_or_else(|| match &node.kind {
                NodeKind::Other(s) => s.clone(),
                kind => format!("{kind:?}").to_ascii_lowercase(),
            });
        let text = (node.kind == NodeKind::Text).then(|| node.text.clone().unwrap_or_default());
        self.layers.push(Layer {
            id: node.id.clone(),
            name: source
                .and_then(|n| n.base().name.clone())
                .unwrap_or_default(),
            role: source.and_then(|n| n.base().role.clone()),
            interactive: source.is_some_and(|n| n.events().is_some()) || node.widget.is_some(),
            kind,
            image_fill: node.fill_type == SceneFillType::Image,
            line_height: node.line_height,
            parent_id: parent.map(str::to_owned),
            depth,
            bounds_px: [x, y, r.size.x, r.size.y],
            bbox: [left, top, w, h],
            fill,
            text,
            font_size: node.font_size,
            font_weight: node.font_weight,
        });
        for child in node.visible_children() {
            self.push(child, nodes, origin, Some(&node.id), depth + 1);
        }
    }
}

pub(super) fn select(
    state: &EditorState,
    args: &Args,
    all_pages: bool,
) -> Result<Vec<Board>, String> {
    let scene = op_pen_loader::editor_state_to_layout_scene(state);
    let wanted = args.get("nodeId");
    let page_id = args.get("pageId");
    let active = state
        .ui
        .active_page_index
        .min(scene.pages.len().saturating_sub(1));
    let mut result = Vec::new();
    for (i, page) in scene.pages.iter().enumerate() {
        let source = state.doc.pages.as_ref().and_then(|pages| pages.get(i));
        let id = source.map_or("0", |p| p.id.as_str());
        if page_id.is_some_and(|s| s != id && s != &page.id)
            || (page_id.is_none() && !all_pages && wanted.is_none() && i != active)
        {
            continue;
        }
        let mut nodes = BTreeMap::new();
        index(
            source.map_or(&state.doc.children, |p| &p.children),
            &mut nodes,
        );
        for root in &page.children {
            let board = if let Some(target) = wanted {
                let Some(found) = find_visible(root, &nodes, target) else {
                    continue;
                };
                if !matches!(found.kind, NodeKind::Frame | NodeKind::Group) {
                    return Err("nodeId must identify a frame or group".into());
                }
                found
            } else if matches!(root.kind, NodeKind::Frame | NodeKind::Group) {
                root
            } else {
                continue;
            };
            let r = board.aggregate_bounds();
            let (width, height) = (r.size.x, r.size.y);
            if !(width > 0. && height > 0. && width.is_finite() && height.is_finite()) {
                if wanted.is_some() {
                    return Err("Board needs positive finite dimensions".into());
                }
                continue;
            }
            let mut item = Board {
                id: board.id.clone(),
                page_id: id.to_owned(),
                name: nodes
                    .get(board.id.as_str())
                    .and_then(|n| n.base().name.clone())
                    .unwrap_or_default(),
                origin_px: [r.origin.x, r.origin.y],
                width,
                height,
                layers: vec![],
                targets: [
                    target(width, height, 1920., 1080., "16:9"),
                    target(width, height, 1080., 1920., "9:16"),
                ],
            };
            item.push(board, &nodes, [r.origin.x, r.origin.y], None, 0);
            if !item.layers.is_empty() {
                result.push(item);
            }
        }
    }
    if result.is_empty() {
        return Err("No visible board with positive dimensions matched pageId/nodeId".into());
    }
    if wanted.is_some() && result.len() > 1 {
        return Err("Ambiguous nodeId, specify pageId".into());
    }
    Ok(result)
}

pub(super) fn manifest(state: &EditorState, args: &Args) -> Result<Value, String> {
    let boards = select(state, args, false)?;
    let tokens: BTreeMap<_, _> = list_variables_snapshot(state)
        .variables
        .into_iter()
        .filter(|v| v.kind == "color")
        .map(|v| (v.name, v.value))
        .collect();
    let palette: BTreeSet<_> = boards
        .iter()
        .flat_map(|b| b.layers.iter())
        .filter_map(|l| l.fill.as_ref())
        .collect();
    Ok(
        json!({"schema":"openpencil.asset-manifest/v1","units":"px","bbox":"normalized-xywh","colorTokens":tokens,"palette":palette,"boards":boards}),
    )
}
