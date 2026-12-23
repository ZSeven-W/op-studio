//! A common millimetre snapshot for DXF, plotted PDF and manufacturing output.
//! Model space remains Y-up until the last step of the target writer.
use super::{
    board::position, layers, Board, Drawing, Entity, Layer, LineType, Point, Shape, Style,
};
use crate::{fills, pen_node_ext::PenNodeExt, EditorState, NodeId};
use jian_ops_schema::{
    node::{PenNode, TextContent},
    PenDocument,
};
use std::collections::BTreeMap;

mod dxf;
mod pdf;
mod read;
pub use pdf::Page;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub struct Graphic {
    pub shape: Shape,
    pub style: Style,
    pub layer: String,
    pub fill: Option<String>,
}
#[derive(Debug, Clone)]
pub struct Label {
    pub at: Point,
    pub height: f64,
    pub text: String,
    pub layer: String,
    pub color: String,
    pub rotation: f64,
}
impl Label {
    pub(super) fn width(&self) -> f64 {
        self.height
            * self
                .text
                .chars()
                .map(|c| if c.is_ascii() { 0.59 } else { 1. })
                .sum::<f64>()
    }
    pub(super) fn corners(&self) -> [Point; 4] {
        let x = Point::from_angle(self.rotation.to_radians());
        let y = x.perp() * self.height;
        let dx = x * self.width();
        [self.at, self.at + dx, self.at + dx + y, self.at + y]
    }
}

#[derive(Default, Clone, Debug)]
pub struct Plot {
    pub graphics: Vec<Graphic>,
    pub labels: Vec<Label>,
    pub layers: BTreeMap<String, Layer>,
    pub warnings: Vec<String>,
}

fn shape_style(board: &Board, node: &PenNode) -> Style {
    let mut style = Style::default();
    if let Some(color) = fills::first_solid_stroke_hex(node) {
        style.color = color.into()
    }
    if let Some(width) = fills::node_stroke_width(node) {
        style.width = width / board.units_per_mm()
    }
    if let Some(dash) = fills::node_stroke(node).and_then(|s| s.dash_pattern.as_ref()) {
        style.line_type = match dash.as_slice() {
            [d, _] if (*d as f64) < board.units_per_mm() => LineType::Dotted,
            [_, _] => LineType::Dashed,
            [_, _, _, _] => LineType::Center,
            _ => LineType::Continuous,
        }
    }
    if style.valid() {
        style
    } else {
        Style::default()
    }
}

impl Board {
    pub fn plot(&self, state: &EditorState) -> Result<Plot, String> {
        let root = self.root(state).ok_or("select a CAD board")?;
        let mut plot = Plot::default();
        for l in self.layers(state) {
            if plot.layers.insert(l.name.clone(), l).is_some() {
                return Err("duplicate layer name".into());
            }
        }
        let mut skipped = 0;
        self.walk(root, |b, n, _, layer| {
            if let Some(o) = b.object(n) {
                plot.graphics.push(Graphic {
                    shape: o.shape,
                    style: shape_style(b, n),
                    layer: layer.into(),
                    fill: fills::first_solid_fill_hex(n).map(str::to_owned),
                });
            } else if let PenNode::Text(t) = n {
                let Some(height) = t
                    .font_size
                    .as_ref()
                    .and_then(|v| v.as_number())
                    .map(|v| v / b.units_per_mm())
                else {
                    skipped += 1;
                    return;
                };
                let TextContent::Plain(text) = &t.content else {
                    skipped += 1;
                    return;
                };
                let rotation = -n.base().rotation.unwrap_or_default();
                plot.labels.push(Label {
                    at: b.plane.to_mm(position(n))
                        - Point::from_angle(rotation.to_radians()).perp() * height,
                    height,
                    text: text.clone(),
                    layer: layer.into(),
                    color: fills::first_solid_fill_hex(n).unwrap_or("#172F49").into(),
                    rotation,
                });
            } else if !n
                .base()
                .explain
                .as_deref()
                .is_some_and(|s| s.starts_with("op:cad-dim "))
            {
                skipped += 1;
            }
        });
        if skipped > 0 {
            plot.warnings
                .push(format!("Skipped {skipped} unsupported design nodes"))
        }
        for a in self.annotations(state) {
            if a.failed {
                plot.warnings
                    .push(format!("Unresolved dimension {}", a.id.as_str()));
                continue;
            }
            let style = Style {
                color: "#0B6B72".into(),
                width: 0.2,
                ..Style::default()
            };
            let layer = "DIMENSIONS".to_owned();
            plot.layers.entry(layer.clone()).or_insert_with(|| Layer {
                id: NodeId::NONE,
                name: layer.clone(),
                style: style.clone(),
                visible: true,
                locked: false,
            });
            for [start, end] in a.lines {
                if start.distance(end) > 1e-8 {
                    plot.graphics.push(Graphic {
                        shape: Shape::Curve(Entity::Line { start, end }),
                        style: style.clone(),
                        layer: layer.clone(),
                        fill: None,
                    });
                }
            }
            let mut label = Label {
                at: a.label,
                height: 3.5,
                text: a.text,
                layer,
                color: style.color,
                rotation: 0.,
            };
            label.at -= Point::new(label.width() / 2., label.height * 0.38);
            plot.labels.push(label)
        }
        Ok(plot)
    }
}

impl Plot {
    pub fn bounds(&self) -> Result<(Point, Point), String> {
        let mut lo = Point::splat(f64::INFINITY);
        let mut hi = Point::splat(f64::NEG_INFINITY);
        for g in &self.graphics {
            let (a, b) = g.shape.bounds()?;
            lo = lo.min(a);
            hi = hi.max(b)
        }
        for text in &self.labels {
            for p in text.corners() {
                lo = lo.min(p);
                hi = hi.max(p)
            }
        }
        if !lo.is_finite() || !hi.is_finite() {
            return Err("no finite CAD geometry".into());
        }
        Ok((lo, hi))
    }

    pub fn document(&self, scale: f64) -> Result<PenDocument, String> {
        let (mut root, plane) = Drawing {
            bounds: Some(self.bounds()?),
            ..Drawing::default()
        }
        .frame(scale)?;
        let board = Board::read(&root).ok_or("invalid board")?;
        let mut groups: BTreeMap<String, PenNode> = BTreeMap::new();
        let mut next = 1;
        let mut allocate = || {
            next += 1;
            format!("n{next}")
        };
        for (name, layer) in &self.layers {
            if name == "0" && layer.visible && !layer.locked {
                continue;
            }
            let mut node = layers::group(name, board.size);
            node.base_mut().id = allocate();
            node.base_mut().visible = Some(layer.visible);
            node.base_mut().locked = Some(layer.locked);
            layer.style.store(&mut node);
            groups.insert(name.clone(), node);
        }
        let children = root.children_mut().ok_or("missing frame")?;
        let mut add = |layer: &str, mut n: PenNode| {
            n.base_mut().id = allocate();
            if let Some(dst) = groups.get_mut(layer).and_then(|g| g.children_mut()) {
                dst.push(n)
            } else {
                children.push(n)
            }
        };
        for g in &self.graphics {
            let mut node = g.shape.node("n2", &plane)?;
            g.style.apply(&mut node, scale);
            if let Some(color) = &g.fill {
                fills::set_primary_fill_hex(&mut node, color);
                fills::set_primary_fill_opacity(&mut node, 0.24);
            }
            add(&g.layer, node)
        }
        for t in &self.labels {
            let at = t.at + Point::from_angle(t.rotation.to_radians()).perp() * t.height;
            let mut node = board
                .text_node(at, t.height, &t.text, &t.color)
                .map_err(|_| "invalid text")?;
            node.base_mut().rotation = Some(-t.rotation);
            add(&t.layer, node)
        }
        children.extend(groups.into_values());
        let mut doc = crate::state::empty_document();
        doc.children.push(root);
        Ok(doc)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum FileAction {
    Import,
    Dxf,
    Pdf(Page),
    Cut,
    Stl,
}

pub struct PartFile {
    pub bytes: Vec<u8>,
    pub name: &'static str,
    pub mime: &'static str,
    pub extension: &'static str,
}

impl super::Plate {
    pub fn cut_plot(&self) -> Plot {
        let mut plot = Plot::default();
        for obj in self.cuts.iter().chain(std::iter::once(&self.outer)) {
            plot.graphics.push(Graphic {
                layer: if obj.id == self.outer.id {
                    "CUT_OUTER"
                } else {
                    "CUT_INNER"
                }
                .into(),
                shape: obj.shape.clone(),
                style: Style::default(),
                fill: None,
            });
        }
        plot
    }
}

impl EditorState {
    pub fn cad_part_file(&self, action: FileAction) -> Result<PartFile, String> {
        let b = match &self.cad {
            Some(c) => c.board(self).ok_or("no active drawing")?,
            None => Board::initial(self),
        };
        let part = b
            .plate(self)
            .map_err(|e| format!("Invalid part: {e:?}"))?
            .ok_or("Define a flat part first (F4)")?;
        match action {
            FileAction::Cut => Ok(PartFile {
                bytes: part.cut_plot().dxf()?.into_bytes(),
                name: "contours.dxf",
                mime: "image/vnd.dxf",
                extension: "dxf",
            }),
            FileAction::Stl => Ok(PartFile {
                bytes: part.mesh()?.stl(),
                name: "part.stl",
                mime: "model/stl",
                extension: "stl",
            }),
            _ => Err("Expected a part export".into()),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OutputOptions {
    pub open: bool,
    pub page: Page,
    pub request: Option<FileAction>,
    pub notice: Option<String>,
}

impl EditorState {
    pub fn cad_plot(&self) -> Result<Plot, String> {
        let board = self
            .cad
            .as_ref()
            .and_then(|s| s.board(self))
            .ok_or("no active drawing")?;
        board.plot(self)
    }
    pub fn cad_file_action(&mut self) -> Option<FileAction> {
        self.cad.as_mut()?.output.request.take()
    }
    pub fn cad_file_notice(&mut self, notice: Option<String>) {
        if let Some(cad) = &mut self.cad {
            cad.output.notice = notice;
        }
    }
    /// Always import into a fresh frame so the existing drawing keeps its
    /// origin, scale, layers and selection history.
    pub fn import_dxf(
        &mut self,
        ids: Option<&mut crate::DocumentIdAllocator>,
        src: &str,
        now: u64,
    ) -> Result<Vec<String>, String> {
        let plot = Plot::read_dxf(src)?;
        let (lo, hi) = plot.bounds()?;
        let scale = (1100. / (hi - lo).max_element()).clamp(0.0001, 1000.);
        let mut frame = plot.document(scale)?.children.remove(0);
        let mut board = Board::read(&frame).ok_or("invalid drawing frame")?;
        board.id = NodeId::NONE;
        if !crate::blank_starter::active_page_is_blank_starter(self)
            && !self.active_children().is_empty()
        {
            board.at.x = self
                .active_children()
                .iter()
                .map(|r| position(r).x + r.width_px().unwrap_or(0.))
                .fold(0., f64::max)
                + 80.;
        }
        let nodes = std::mem::take(frame.children_mut().ok_or("empty DXF")?);
        let root = board
            .place(
                self,
                ids.map(|a| a as &mut dyn crate::IdAllocator),
                nodes,
                &NodeId::NONE,
                now,
            )
            .map_err(|e| format!("DXF import: {e:?}"))?;
        self.set_single_selection(root);
        self.cad_start();
        self.cad_file_notice(plot.warnings.first().cloned());
        Ok(plot.warnings)
    }
}
