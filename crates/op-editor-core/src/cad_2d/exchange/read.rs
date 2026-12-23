//! Model-space, planar text DXF. Unknown records are counted rather than
//! accidentally interpreting their coordinates as a supported entity.
use super::{
    dxf::valid_name, Entity, Graphic, Label, Layer, LineType, NodeId, Plot, Point, Shape, Style,
};
use crate::cad_2d::Arc;
use std::{collections::BTreeMap, f64::consts::TAU};

type Result<T> = std::result::Result<T, String>;
type Fields<'a> = &'a [(i16, &'a str)];

fn get<'a>(tags: Fields<'a>, code: i16) -> Option<&'a str> {
    tags.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}
fn number(raw: &str) -> Result<f64> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("invalid DXF number {raw:?}"))
}
fn val(tags: Fields<'_>, code: i16) -> Result<f64> {
    number(get(tags, code).ok_or_else(|| format!("missing DXF group {code}"))?)
}
fn opt(tags: Fields<'_>, code: i16, default: f64) -> Result<f64> {
    get(tags, code).map(number).unwrap_or(Ok(default))
}
fn integer(tags: Fields<'_>, code: i16, default: i32) -> Result<i32> {
    get(tags, code).map_or(Ok(default), |v| {
        v.trim()
            .parse()
            .map_err(|_| format!("invalid DXF integer for group {code}"))
    })
}
fn point(tags: Fields<'_>, code: i16, scale: f64) -> Result<Point> {
    Ok(Point::new(val(tags, code)?, val(tags, code + 10)?) * scale)
}

fn style(tags: Fields<'_>, mut s: Style) -> Result<Style> {
    let rgb = integer(tags, 420, -1)?;
    let palette = [
        "", "#FF0000", "#FFFF00", "#00FF00", "#00FFFF", "#0000FF", "#FF00FF", "#172F49", "#808080",
        "#BFBFBF",
    ];
    if (0..=0xffffff).contains(&rgb) {
        s.color = format!("#{rgb:06X}")
    } else if let Some(color) = palette
        .get(integer(tags, 62, 256)?.unsigned_abs() as usize)
        .filter(|s| !s.is_empty())
    {
        s.color = (*color).into()
    }
    let width = integer(tags, 370, -1)?;
    if (1..=211).contains(&width) {
        s.width = width as f64 / 100.
    }
    if let Some(name) = get(tags, 6) {
        let name = name.to_ascii_uppercase();
        if name.starts_with("CENTER") {
            s.line_type = LineType::Center
        } else if name.starts_with("DASH") || name.starts_with("HIDDEN") {
            s.line_type = LineType::Dashed
        } else if name.starts_with("DOT") {
            s.line_type = LineType::Dotted
        } else if name == "CONTINUOUS" {
            s.line_type = LineType::Continuous
        }
    }
    Ok(s)
}

fn polyline(mut vertices: Vec<(Point, f64)>, closed: bool) -> Result<Vec<Shape>> {
    if closed && vertices.len() > 1 && vertices.first().map(|p| p.0) == vertices.last().map(|p| p.0)
    {
        vertices.pop();
    }
    if vertices.len() < 2 {
        return Err("not enough polyline vertices".into());
    }
    if vertices.iter().all(|v| v.1 == 0.) {
        return Ok(vec![Shape::Polyline {
            points: vertices.into_iter().map(|v| v.0).collect(),
            closed,
        }]);
    }
    let mut shapes = vec![];
    for i in 0..vertices.len() - usize::from(!closed) {
        let (start, bulge) = vertices[i];
        let end = vertices[(i + 1) % vertices.len()].0;
        let entity = if bulge.abs() < 1e-12 {
            Entity::Line { start, end }
        } else {
            let v = end - start;
            let center = start + 0.5 * v + v.perp() * ((1. - bulge * bulge) / (4. * bulge));
            Entity::Arc(Arc {
                center,
                radius: center.distance(start),
                start: (start - center).to_angle(),
                sweep: 4. * bulge.atan(),
            })
        };
        shapes.push(Shape::Curve(entity));
    }
    Ok(shapes)
}

fn until_zero(tags: Fields<'_>, start: usize) -> usize {
    start
        + tags[start..]
            .iter()
            .position(|t| t.0 == 0)
            .unwrap_or(tags.len() - start)
}

fn length_factor(unit: i32, plot: &mut Plot) -> Result<f64> {
    Ok(match unit {
        0 => {
            plot.warnings
                .push("No drawing units. Assumed millimeters".into());
            1.
        }
        1 => 25.4,
        2 => 304.8,
        3 => 1_609_344.,
        4 => 1.,
        5 => 10.,
        6 => 1000.,
        7 => 1_000_000.,
        8 => 0.0000254,
        9 => 0.0254,
        10 => 914.4,
        11 => 1e-7,
        12 => 1e-6,
        13 => 0.001,
        14 => 100.,
        15 => 10000.,
        16 => 100000.,
        _ => return Err(format!("unsupported DXF units {unit}")),
    })
}

fn planar(tags: Fields<'_>) -> Result<bool> {
    for &(code, s) in tags {
        let z = match code {
            30 | 31 | 38 | 210 | 220 => 0.,
            230 => 1.,
            _ => continue,
        };
        if number(s)? != z {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Plot {
    pub const DXF_LIMIT: usize = 32 * 1024 * 1024;
    pub fn read_dxf(text: &str) -> Result<Self> {
        if text.len() > Self::DXF_LIMIT || text.contains('\0') {
            return Err("expected text DXF up to 32 MiB".into());
        }
        let mut lines = text.trim_start_matches('\u{feff}').trim_end().lines();
        let mut tags = vec![];
        while let Some(group) = lines.next() {
            if tags.len() >= 1_500_000 {
                return Err("too many DXF groups".into());
            }
            let code = group
                .trim()
                .parse::<i16>()
                .map_err(|_| format!("expected DXF group code at line {}", tags.len() * 2 + 1))?;
            let value = lines.next().ok_or("unpaired DXF group code")?;
            if value.len() > 16384 {
                return Err("oversized DXF value".into());
            }
            if code != 999 {
                tags.push((code, if code == 1 { value } else { value.trim() }))
            }
        }
        if tags.last() != Some(&(0, "EOF")) {
            return Err("incomplete DXF".into());
        }
        let mut plot = Plot::default();
        let mut unit = 0;
        let mut entities = None;
        let mut section = "";
        let mut i = 0;
        while i < tags.len() {
            let (code, kind) = tags[i];
            i += 1;
            if code == 9 && kind == "$INSUNITS" && section == "HEADER" {
                unit = integer(&tags[i..until_zero(&tags, i)], 70, 0)?;
            }
            if code != 0 {
                continue;
            }
            match kind {
                "SECTION" => {
                    if !section.is_empty() {
                        return Err("nested DXF section".into());
                    }
                    section = tags
                        .get(i)
                        .filter(|t| t.0 == 2)
                        .ok_or("missing DXF section name")?
                        .1;
                    if section == "ENTITIES" {
                        entities = Some((i + 1, 0))
                    }
                }
                "ENDSEC" => {
                    if let Some((_, end)) = entities.as_mut().filter(|_| section == "ENTITIES") {
                        *end = i - 1
                    }
                    section = "";
                }
                "LAYER" if section == "TABLES" => {
                    let t = &tags[i..until_zero(&tags, i)];
                    let name = get(t, 2).ok_or("missing DXF layer name")?;
                    if !valid_name(name) {
                        return Err("invalid DXF layer name".into());
                    }
                    let flags = integer(t, 70, 0)?;
                    let layer = Layer {
                        id: NodeId::NONE,
                        name: name.into(),
                        locked: flags & 4 != 0,
                        visible: flags & 1 == 0 && integer(t, 62, 7)? >= 0,
                        style: style(t, Style::default())?,
                    };
                    plot.layers.insert(name.into(), layer);
                }
                _ => {}
            }
        }
        let scale = length_factor(unit, &mut plot)?;
        let (start, end) = entities
            .filter(|(a, b)| a < b)
            .ok_or("missing or empty ENTITIES section")?;
        if !section.is_empty() {
            return Err("incomplete DXF section".into());
        }
        plot.read_entities(&tags[start..end], scale)?;
        plot.bounds()?;
        Ok(plot)
    }

    fn read_entities(&mut self, tags: Fields<'_>, scale: f64) -> Result<()> {
        let mut skipped = BTreeMap::new();
        let mut i = 0;
        while i < tags.len() {
            let (0, kind) = tags[i] else {
                return Err("expected a DXF entity".into());
            };
            let end = until_zero(tags, i + 1);
            let t = &tags[i + 1..end];
            i = end;
            if !matches!(
                kind,
                "LINE" | "CIRCLE" | "ARC" | "LWPOLYLINE" | "POLYLINE" | "TEXT"
            ) || integer(t, 67, 0)? != 0
                || !planar(t)?
            {
                *skipped.entry(kind).or_insert(0usize) += 1;
                continue;
            }
            let name = get(t, 8).unwrap_or("0");
            if !valid_name(name) {
                return Err("invalid DXF layer".into());
            }
            let layer = self.layers.entry(name.into()).or_insert_with(|| Layer {
                id: NodeId::NONE,
                name: name.into(),
                style: Style::default(),
                visible: true,
                locked: false,
            });
            let style = style(t, layer.style.clone())?;
            let shapes = match kind {
                "LINE" => vec![Shape::Curve(Entity::Line {
                    start: point(t, 10, scale)?,
                    end: point(t, 11, scale)?,
                })],
                "CIRCLE" | "ARC" => {
                    let center = point(t, 10, scale)?;
                    let radius = val(t, 40)? * scale;
                    let entity = if kind == "CIRCLE" {
                        Entity::Circle { center, radius }
                    } else {
                        let start = val(t, 50)?.to_radians();
                        let sweep = (val(t, 51)?.to_radians() - start).rem_euclid(TAU);
                        Entity::Arc(Arc {
                            center,
                            radius,
                            start: start.rem_euclid(TAU),
                            sweep,
                        })
                    };
                    vec![Shape::Curve(entity)]
                }
                "LWPOLYLINE" => {
                    let mut vertices = vec![];
                    let mut fields = t;
                    while let Some(start) = fields.iter().position(|tag| tag.0 == 10) {
                        let rest = &fields[start..];
                        let len = 1 + rest[1..]
                            .iter()
                            .position(|tag| tag.0 == 10)
                            .unwrap_or(rest.len() - 1);
                        vertices
                            .push((point(&rest[..len], 10, scale)?, opt(&rest[..len], 42, 0.)?));
                        fields = &rest[len..];
                    }
                    if integer(t, 90, -1)? != vertices.len() as i32 {
                        return Err("polyline vertex count mismatch".into());
                    }
                    polyline(vertices, integer(t, 70, 0)? & 1 != 0)?
                }
                "POLYLINE" => {
                    let flags = integer(t, 70, 0)?;
                    let mut supported = flags & 0b01111110 == 0;
                    let mut vertices = vec![];
                    while tags.get(i) == Some(&(0, "VERTEX")) {
                        let end = until_zero(tags, i + 1);
                        let v = &tags[i + 1..end];
                        supported &= planar(v)?;
                        if supported {
                            vertices.push((point(v, 10, scale)?, opt(v, 42, 0.)?));
                        }
                        i = end;
                    }
                    if tags.get(i) != Some(&(0, "SEQEND")) {
                        return Err("unterminated POLYLINE".into());
                    }
                    i = until_zero(tags, i + 1);
                    if !supported {
                        *skipped.entry(kind).or_default() += 1;
                        continue;
                    }
                    polyline(vertices, flags & 1 != 0)?
                }
                "TEXT" => {
                    let height = val(t, 40)? * scale;
                    let text = get(t, 1).ok_or("missing DXF text")?;
                    if height <= 0. {
                        return Err("invalid DXF text height".into());
                    }
                    self.labels.push(Label {
                        at: point(t, 10, scale)?,
                        text: text.into(),
                        height,
                        rotation: opt(t, 50, 0.)?,
                        color: style.color,
                        layer: name.into(),
                    });
                    continue;
                }
                _ => unreachable!(),
            };
            for shape in shapes {
                shape.bounds()?;
                self.graphics.push(Graphic {
                    shape,
                    layer: name.into(),
                    style: style.clone(),
                    fill: None,
                });
            }
        }
        for (kind, count) in skipped {
            self.warnings.push(format!("Skipped {count} × {kind}"))
        }
        Ok(())
    }
}
