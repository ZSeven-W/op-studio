//! Linked 3D inspection, local to the drawing. Picking uses the same
//! perspective projection and indexed triangles as the renderer.
use super::{
    paint::{label, number},
    PaintCx, Rect, P,
};
use crate::{widgets::editor_state_ext::translate, Color, Theme};
use jian_widgets::scene3d::{Camera3d, Mat4, Object3d, Scene3d, Vec3};
use op_editor_core::{
    cad_2d::{Board, CadSession, Entity, Object, Plate, PlateMesh, Point, Shape},
    tracked_doc::DocEpoch,
    EditorState, NodeId,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

struct Model {
    part: Plate,
    mesh: PlateMesh,
}
struct Cached {
    epoch: DocEpoch,
    id: NodeId,
    model: Option<Rc<Model>>,
}
thread_local! {static LAST:RefCell<Option<Cached>>=const{RefCell::new(None)};}

fn model(state: &EditorState, b: &Board) -> Option<Rc<Model>> {
    let epoch = state.doc.epoch();
    LAST.with(|slot| {
        if let Some(entry) = slot
            .borrow()
            .as_ref()
            .filter(|c| c.epoch == epoch && c.id == b.id)
        {
            return entry.model.clone();
        }
        let model = b.plate(state).ok().flatten().and_then(|part| {
            let mesh = part.mesh().ok()?;
            Some(Rc::new(Model { part, mesh }))
        });
        *slot.borrow_mut() = Some(Cached {
            epoch,
            id: b.id.clone(),
            model: model.clone(),
        });
        model
    })
}

struct Viewport {
    card: Rect,
    scene: Rect,
}
impl Viewport {
    fn layout(full: Rect, cad: &CadSession) -> Option<Self> {
        if !cad.view.open || full.size.x < 335. || full.size.y < 360. {
            return None;
        }
        let stacked = full.size.x < 665. && cad.part.open;
        let w = (full.size.x * 0.305)
            .clamp(264., 458.)
            .min(full.size.x - 76.);
        let top = if stacked && full.size.x >= 600. {
            388.
        } else if full.size.x < 600. {
            134.
        } else {
            103.
        };
        let bottom = if stacked && full.size.x < 600. {
            310.
        } else {
            55.
        };
        let h = (0.64 * w + 123.).min(full.size.y - top - bottom);
        if h < 200. {
            return None;
        }
        let card = Rect::xywh(
            full.origin.x + full.size.x - w - 14.,
            full.origin.y + top,
            w,
            h,
        );
        Some(Self {
            card,
            scene: Rect::xywh(card.origin.x + 7., card.origin.y + 39., w - 14., h - 114.),
        })
    }
    fn button(&self, i: usize) -> Rect {
        let right = self.card.origin.x + self.card.size.x;
        Rect::xywh(
            right - 34. - (5 - i) as f32 * 30.,
            self.card.origin.y + 6.,
            27.,
            27.,
        )
    }
}

fn camera(m: &Model, cad: &CadSession, r: Rect) -> Camera3d {
    let yaw = cad.view.yaw.to_radians();
    let tilt = cad.view.pitch.to_radians();
    let side = Vec3::new(yaw.cos(), yaw.sin(), 0.);
    let up = side.cross(Vec3::Z) * (-tilt.cos()) + Vec3::Z * tilt.sin();
    let direction = side.cross(up);
    let fov = 28_f32.to_radians();
    let tan = (fov * 0.5).tan();
    let aspect = r.size.x / r.size.y;
    let sz = m.part.size();
    let half = Vec3::new(sz.x as f32, sz.y as f32, m.part.thickness as f32) * 0.5;
    let mut dist = 0f32;
    for i in 0..8 {
        let p = half * Vec3::from_array([1, 2, 4].map(|bit| if i & bit == 0 { 1. } else { -1. }));
        let need = p.dot(up).abs().max(p.dot(side).abs() / aspect);
        dist = dist.max(p.dot(direction) + need * 1.14 / tan);
    }
    Camera3d {
        eye: direction * dist,
        up,
        target: Vec3::ZERO,
        fov_y: fov,
        near: dist * 0.001,
        far: dist + half.length() * 2.,
    }
}

fn scene(m: &Model, cad: &CadSession, r: Rect, selected: &NodeId) -> Scene3d {
    let camera = camera(m, cad, r);
    let light = Vec3::new(-0.54, -0.45, 0.78);
    let accent = Color::rgb_u8(247, 145, 45);
    let top = if &m.part.outer.id == selected {
        accent
    } else {
        Color::rgb_u8(111, 177, 230)
    };
    let mut objects = vec![Object3d::new(0, m.mesh.faces.clone(), Mat4::IDENTITY, top)];
    for (index, (id, wall)) in m.mesh.walls.iter().enumerate() {
        let color = if id == selected {
            accent
        } else {
            Color::rgb_u8(62, 124, 193)
        };
        objects.push(Object3d::new(
            index as u64,
            wall.clone(),
            Mat4::IDENTITY,
            color,
        ));
    }
    Scene3d {
        camera,
        objects,
        ambient: 0.46,
        light_direction: light,
        ..Default::default()
    }
}

fn middle(obj: &Object) -> Option<Point> {
    let (lo, hi) = obj.shape.bounds().ok()?;
    Some(lo + (hi - lo) * 0.5)
}
fn project(m: &Model, c: &Camera3d, r: Rect, p: Point) -> Option<P> {
    let q = (p - m.mesh.center).as_vec2();
    c.project(r, Vec3::new(q.x, q.y, m.part.thickness as f32 * 0.5))
}
fn pick(m: &Model, s: &Scene3d, r: Rect, p: P) -> Option<NodeId> {
    // Empty space in the center of a through-cut has no triangle to hit.
    // Offer its projected center as an additional, explicit pick target.
    let nearest = m
        .part
        .cuts
        .iter()
        .filter_map(|o| {
            let point = project(m, &s.camera, r, middle(o)?)?;
            let d = point.distance(p);
            (d <= 7.).then_some((d, o.id.clone()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, id)) = nearest {
        return Some(id);
    }
    let hit = s.pick(r, p)?;
    m.mesh.walls.get(hit.id as usize).map(|(id, _)| id.clone())
}

pub(super) fn click(state: &mut EditorState, full: Rect, p: P) -> bool {
    let Some(cad) = state.cad.as_ref() else {
        return false;
    };
    let Some(v) = Viewport::layout(full, cad) else {
        return false;
    };
    if !v.card.contains(p) {
        return false;
    }
    if let Some(i) = (0..6).find(|i| v.button(*i).contains(p)) {
        let view = &mut state.cad.as_mut().unwrap().view;
        match i {
            0 => view.yaw = (view.yaw - 15.).rem_euclid(360.),
            1 => view.yaw = (view.yaw + 15.).rem_euclid(360.),
            2 => {
                view.pitch = if view.pitch >= 70. {
                    12.
                } else {
                    view.pitch + 15.
                }
            }
            3 => {
                view.pitch = if view.pitch == 0. { 36. } else { 0. };
                view.yaw = if view.pitch == 0. { 0. } else { -25. };
            }
            4 => {
                view.measure = !view.measure;
                view.anchor = NodeId::NONE;
            }
            _ => view.open = false,
        }
    } else if v.scene.contains(p) {
        let Some(m) = cad.board(state).and_then(|b| model(state, &b)) else {
            return true;
        };
        let s = scene(&m, cad, v.scene, &state.selection.anchor);
        if let Some(id) = pick(&m, &s, v.scene, p) {
            let cad = state.cad.as_mut().unwrap();
            if cad.view.measure
                && (!cad.view.anchor.is_real() || cad.view.anchor != state.selection.anchor)
            {
                cad.view.anchor = id.clone();
            }
            cad.part.selected = id.clone();
            state.set_single_selection(id);
        }
    }
    true
}

const ICONS: [&str; 6] = [
    "M18 5l-8 7 8 7M6 5v14",
    "M6 5l8 7-8 7M18 5v14",
    "M5 10l7-6 7 6M12 4v16M4 20h16",
    "M4 5h16v14H4zM8 9h8v6H8z",
    "M3 15L15 3l6 6L9 21zM7 11l3 3M11 7l2 2M15 3l3 3",
    "M6 6l12 12M6 18L18 6",
];
fn details(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    cad: &CadSession,
    m: &Model,
    r: Rect,
    camera: &Camera3d,
) -> String {
    let selected = &state.selection.anchor;
    let Some(obj) = m.part.cuts.iter().find(|o| &o.id == selected) else {
        return format!(
            "{} × {} × {} mm",
            number(m.part.size().x),
            number(m.part.size().y),
            number(m.part.thickness)
        );
    };
    let Some(center) = middle(obj) else {
        return String::new();
    };
    let accent = Color::rgb_u8(246, 153, 42);
    if let Some(c) = project(m, camera, r, center) {
        cx.backend
            .stroke_oval(Rect::xywh(c.x - 7., c.y - 7., 14., 14.), accent, 2.);
        if cad.view.measure {
            if let Some(a) = m
                .part
                .cuts
                .iter()
                .find(|o| o.id == cad.view.anchor && &o.id != selected)
                .and_then(middle)
            {
                if let Some(p) = project(m, camera, r, a) {
                    cx.backend.stroke_line(p, c, accent, 2.);
                    return format!(
                        "{} mm    ΔX {}    ΔY {}",
                        number(a.distance(center)),
                        number(center.x - a.x),
                        number(center.y - a.y)
                    );
                }
            }
        }
    }
    let info = if let Shape::Curve(Entity::Circle { radius, .. }) = obj.shape {
        format!("Ø{}", number(2. * radius))
    } else {
        let (l, h) = obj.shape.bounds().unwrap();
        format!("{} × {}", number(h.x - l.x), number(h.y - l.y))
    };
    format!(
        "{info} mm    X {}    Y {}",
        number(center.x),
        number(center.y)
    )
}

pub(super) fn paint(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    full: Rect,
    t: &Theme,
    cad: &CadSession,
) {
    let Some(v) = Viewport::layout(full, cad) else {
        return;
    };
    let Some(b) = cad.board(state) else { return };
    let tr = |key| translate(&state.editor_ui, key);
    let card = v.card;
    let width = card.size.x;
    cx.backend.fill_round_rect(card, 12., t.popover);
    cx.backend.stroke_round_rect(card, 12., t.border, 1.);
    label(
        cx,
        card.origin + P::new((width - 185.) * 0.5, 20.),
        width - 195.,
        tr("cad.preview3d"),
        t.foreground,
    );
    for (i, icon) in ICONS.iter().enumerate() {
        let r = v.button(i);
        let selected = i == 4 && cad.view.measure;
        let hover = cad.pointer.is_some_and(|p| r.contains(P::from_array(p)));
        if selected || hover {
            cx.backend
                .fill_round_rect(r, 6., if selected { t.primary } else { t.button_hover });
        }
        cx.backend.stroke_svg_path(
            icon,
            r.origin + P::splat(4.),
            19.,
            if selected {
                t.primary_foreground
            } else {
                t.foreground
            },
            1.6,
        );
    }
    let r = v.scene;
    let middle = r.origin + r.size * 0.5;
    let Some(m) = model(state, &b) else {
        let hint = if matches!(b.plate(state), Ok(None)) {
            "cad.partFirst"
        } else {
            "cad.meshInvalid"
        };
        label(cx, middle, r.size.x - 10., tr(hint), t.muted_foreground);
        return;
    };
    let scene = scene(&m, cad, r, &state.selection.anchor);
    let camera = scene.camera;
    let background = if t.background.r > 0.5 {
        Color::rgb_u8(234, 241, 249)
    } else {
        Color::rgb_u8(24, 31, 44)
    };
    cx.backend.fill_round_rect(r, 8., background);
    cx.backend.draw_scene_3d(r, Arc::new(scene));
    let info = details(cx, state, cad, &m, r, &camera);
    let pos = |dy| P::new(middle.x, r.origin.y + r.size.y + dy);
    label(cx, pos(16.), width - 18., &info, t.foreground);
    let stats = format!(
        "{} mm²    {} mm³",
        number(m.part.area),
        number(m.part.area * m.part.thickness)
    );
    label(cx, pos(36.), width - 18., &stats, t.muted_foreground);
    let note = if cad.view.measure {
        tr("cad.centerGap").to_owned()
    } else {
        m.part.clearance.map_or_else(
            || tr("cad.validSolid").into(),
            |d| {
                format!(
                    "{}   ·   {} {} mm",
                    tr("cad.validSolid"),
                    tr("cad.clearance"),
                    number(d)
                )
            },
        )
    };
    label(cx, pos(56.), width - 18., &note, t.primary);
}
