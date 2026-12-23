//! ASCII DXF (AC1021, UTF-8). Angles in the XY plane increase counterclockwise.
use super::{Entity, LineType, Plot, Point, Shape, Style};
use std::{
    collections::BTreeMap,
    fmt::{Display, Write},
};

struct Writer {
    raw: String,
    handle: u32,
}
impl Writer {
    fn put(&mut self, code: u16, value: impl Display) {
        writeln!(self.raw, "{code}\r\n{value}\r").unwrap();
    }
    fn number(&mut self, code: u16, v: f64) {
        let s = format!("{v:.12}");
        self.put(code, s.trim_end_matches('0').trim_end_matches('.'))
    }
    fn point(&mut self, code: u16, p: Point) {
        self.number(code, p.x);
        self.number(code + 10, p.y);
    }
    fn start(&mut self, name: &str) {
        self.put(0, "SECTION");
        self.put(2, name);
    }
    fn record(&mut self, kind: &str) {
        self.handle += 1;
        self.put(0, kind);
        self.put(5, format!("{:X}", self.handle));
    }
    fn table(&mut self, kind: &str, n: usize) {
        self.put(0, "TABLE");
        self.put(2, kind);
        self.handle += 1;
        self.put(5, format!("{:X}", self.handle));
        self.put(100, "AcDbSymbolTable");
        self.put(70, n)
    }
    fn style(&mut self, style: &Style) {
        self.put(6, linetype(style.line_type));
        self.put(62, 7);
        if let Ok(rgb) = u32::from_str_radix(style.color.trim_start_matches('#'), 16) {
            self.put(420, rgb)
        }
        let width = (style.width * 100.).round() as i32;
        let nearest = [
            0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140,
            158, 200, 211,
        ]
        .into_iter()
        .min_by_key(|w| (width - w).abs())
        .unwrap_or(25);
        self.put(370, nearest);
    }
    fn header(&mut self, kind: &str, layer: &str, style: &Style) {
        self.record(kind);
        self.put(100, "AcDbEntity");
        self.put(8, layer);
        self.style(style)
    }
    fn shape(&mut self, s: &Shape, layer: &str, style: &Style) {
        match s {
            Shape::Curve(Entity::Line { start, end }) => {
                self.header("LINE", layer, style);
                self.put(100, "AcDbLine");
                self.point(10, *start);
                self.put(30, 0);
                self.point(11, *end);
                self.put(31, 0);
            }
            Shape::Curve(Entity::Rectangle { a, b }) => {
                self.polyline(
                    &[*a, Point::new(b.x, a.y), *b, Point::new(a.x, b.y)],
                    true,
                    layer,
                    style,
                );
            }
            Shape::Polyline { points, closed } => self.polyline(points, *closed, layer, style),
            Shape::Curve(e) => {
                let Entity::Circle { center, radius } = e.carrier() else {
                    unreachable!()
                };
                self.header(
                    if matches!(e, Entity::Arc(_)) {
                        "ARC"
                    } else {
                        "CIRCLE"
                    },
                    layer,
                    style,
                );
                self.put(100, "AcDbCircle");
                self.point(10, center);
                self.put(30, 0);
                self.number(40, radius);
                if let Entity::Arc(a) = e {
                    self.put(100, "AcDbArc");
                    let start = a.start + a.sweep.min(0.);
                    self.number(50, start.to_degrees().rem_euclid(360.));
                    self.number(51, (start + a.sweep.abs()).to_degrees().rem_euclid(360.));
                }
            }
        }
    }
    fn polyline(&mut self, points: &[Point], closed: bool, layer: &str, style: &Style) {
        self.header("LWPOLYLINE", layer, style);
        self.put(100, "AcDbPolyline");
        self.put(90, points.len());
        self.put(70, u8::from(closed));
        for &p in points {
            self.point(10, p)
        }
    }
}

fn linetype(kind: LineType) -> &'static str {
    match kind {
        LineType::Continuous => "CONTINUOUS",
        LineType::Dashed => "DASHED",
        LineType::Center => "CENTER",
        LineType::Dotted => "DOT",
    }
}
pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 255
        && !name
            .chars()
            .any(|c| c.is_control() || "<>/\\\":;?*|=,`".contains(c))
}
impl Plot {
    pub fn dxf(&self) -> Result<String, String> {
        let (lo, hi) = self.bounds()?;
        let mut layers: BTreeMap<String, (Style, bool, bool)> = BTreeMap::new();
        for (name, layer) in &self.layers {
            layers.insert(
                name.clone(),
                (layer.style.clone(), layer.visible, layer.locked),
            );
        }
        for name in std::iter::once("0")
            .chain(self.graphics.iter().map(|g| g.layer.as_str()))
            .chain(self.labels.iter().map(|l| l.layer.as_str()))
        {
            layers
                .entry(name.into())
                .or_insert((Style::default(), true, false));
        }
        let mut w = Writer {
            raw: String::new(),
            handle: 32,
        };
        w.start("HEADER");
        for (key, code, value) in [
            ("$ACADVER", 1, "AC1021"),
            ("$INSUNITS", 70, "4"),
            ("$MEASUREMENT", 70, "1"),
            ("$HANDSEED", 5, "FFFFFF"),
        ] {
            w.put(9, key);
            w.put(code, value)
        }
        for (key, p) in [("$EXTMIN", lo), ("$EXTMAX", hi)] {
            w.put(9, key);
            w.point(10, p);
            w.put(30, 0)
        }
        w.put(0, "ENDSEC");
        w.start("TABLES");
        w.table("LTYPE", 6);
        for (name, kind) in [
            ("ByLayer", LineType::Continuous),
            ("ByBlock", LineType::Continuous),
            ("CONTINUOUS", LineType::Continuous),
            ("DASHED", LineType::Dashed),
            ("CENTER", LineType::Center),
            ("DOT", LineType::Dotted),
        ] {
            let dash = Style {
                line_type: kind,
                ..Style::default()
            }
            .pattern();
            w.record("LTYPE");
            w.put(100, "AcDbSymbolTableRecord");
            w.put(100, "AcDbLinetypeTableRecord");
            w.put(2, name);
            w.put(70, 0);
            w.put(3, name);
            w.put(72, 65);
            w.put(73, dash.len());
            w.number(40, dash.iter().sum());
            for (i, v) in dash.iter().enumerate() {
                w.number(49, if i % 2 == 0 { *v } else { -v });
                w.put(74, 0)
            }
        }
        w.put(0, "ENDTAB");
        w.table("LAYER", layers.len());
        for (name, (style, visible, locked)) in layers {
            if !valid_name(&name) {
                return Err(format!("invalid DXF layer name: {name:?}"));
            }
            w.record("LAYER");
            w.put(100, "AcDbSymbolTableRecord");
            w.put(100, "AcDbLayerTableRecord");
            w.put(2, name);
            w.put(70, if locked { 4 } else { 0 });
            w.put(62, if visible { 7 } else { -7 });
            w.put(6, linetype(style.line_type));
            if let Ok(rgb) = u32::from_str_radix(style.color.trim_start_matches('#'), 16) {
                w.put(420, rgb)
            }
            w.put(370, (style.width * 100.).round() as u32);
        }
        w.put(0, "ENDTAB");
        w.put(0, "ENDSEC");
        w.start("ENTITIES");
        for g in &self.graphics {
            w.shape(&g.shape, &g.layer, &g.style)
        }
        for t in &self.labels {
            if t.text.trim().is_empty() {
                continue;
            }
            w.header(
                "TEXT",
                &t.layer,
                &Style {
                    color: t.color.clone(),
                    ..Style::default()
                },
            );
            w.put(100, "AcDbText");
            w.point(10, t.at);
            w.put(30, 0);
            w.number(40, t.height);
            w.put(1, t.text.replace(char::is_control, " "));
            w.number(50, t.rotation);
            w.put(100, "AcDbText");
        }
        w.put(0, "ENDSEC");
        w.put(0, "EOF");
        Ok(w.raw)
    }
}
