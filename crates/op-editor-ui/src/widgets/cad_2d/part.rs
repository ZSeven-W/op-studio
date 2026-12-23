//! Flat part inspector. The drawing remains interactive outside the panel.
use super::{canvas, paint::label, HostInteractionSurface, PaintCx, Rect, P};
use crate::{widgets::editor_state_ext::translate, Color, Theme};
use op_editor_core::{
    cad_2d::{Board, CadSession, Entity, PartInput as Input, PartMode as Mode, PlateEdit, Point},
    EditorState,
};

pub(super) fn act(host: &mut impl HostInteractionSurface, event: Input) {
    let now = host.host_now_ms();
    let (state, ids, _, _) = host.ix_alloc_fields_mut();
    state.cad_part_input(ids, event, now);
    host.host_mark_dirty();
}

fn region(full: Rect) -> Rect {
    let w = (full.size.x - 78.).clamp(160., 238.);
    let top = if full.size.x < 600. {
        full.size.y - 305.
    } else {
        104.
    };
    Rect::xywh(full.origin.x + 68., full.origin.y + top.max(92.), w, 264.)
}

struct Entry {
    rect: Rect,
    event: Input,
    title: &'static str,
    active: bool,
}

fn entries(cad: &CadSession, r: Rect) -> Vec<Entry> {
    let m = cad.part.mode;
    let mut items = vec![];
    let w = r.size.x;
    let mut add = |x: f32, y: f32, width: f32, title, event, active| {
        items.push(Entry {
            rect: Rect::xywh(r.origin.x + x, r.origin.y + y, width, 27.),
            title,
            event,
            active,
        })
    };
    add(w - 36., 7., 27., "×", Input::Open, false);
    if m == Mode::Define {
        add(10., 74., w - 20., "cad.partAll", Input::All, false);
        add(10., 106., w - 20., "common.cancel", Input::Clear, false);
    } else {
        let cell = (w - 26.) * 0.5;
        for (i, (mode, key)) in [
            (Mode::Size, "cad.partDims"),
            (Mode::Hole, "cad.partHole"),
            (Mode::Window, "cad.partWindow"),
            (Mode::Grid, "cad.partGrid"),
            (Mode::Pattern, "cad.partInsets"),
            (Mode::Unlink, "cad.partUnlink"),
        ]
        .into_iter()
        .enumerate()
        {
            add(
                10. + (i % 2) as f32 * (cell + 6.),
                61. + (i / 2) as f32 * 31.,
                cell,
                key,
                Input::Mode(mode),
                mode == m,
            )
        }
    }
    if m != Mode::Define && cad.part.selected.is_real() {
        add(10., 226., 66., "common.delete", Input::Remove, false);
        add(82., 226., w - 92., "common.apply", Input::Apply, true);
    } else {
        add(
            10.,
            226.,
            w - 20.,
            if m == Mode::Unlink {
                "cad.partUnlink"
            } else {
                "common.apply"
            },
            Input::Apply,
            true,
        );
    }
    items
}

pub(super) fn click(host: &mut impl HostInteractionSurface, full: Rect, p: P) {
    let state = host.host_editor_state_mut();
    let cad = state.cad.as_ref().unwrap();
    let r = region(full);
    if r.contains(p) {
        if let Some(item) = entries(cad, r).into_iter().find(|e| e.rect.contains(p)) {
            act(host, item.event);
        }
    } else if let Some(board) = cad.board(state) {
        let doc = canvas::canvas_doc_point_unclamped(state, p.x, p.y);
        act(host, Input::Pick(board.to_mm(doc.as_dvec2())));
    }
}

pub(super) fn key(host: &mut impl HostInteractionSurface, key: &str) -> bool {
    let state = host.host_editor_state_mut();
    let Some(cad) = &state.cad else {
        return false;
    };
    if !cad.part.open {
        if key == "Delete" || key == "Backspace" {
            let id = state.selection.anchor.clone();
            let Some(b) = cad.board(state) else {
                return false;
            };
            if id.is_real()
                && b.plate(state)
                    .ok()
                    .flatten()
                    .is_some_and(|p| p.contains(&id))
            {
                let now = host.host_now_ms();
                let (s, ids, _, _) = host.ix_alloc_fields_mut();
                let result = b.edit_plate(
                    s,
                    ids.map(|a| a as &mut dyn op_editor_core::IdAllocator),
                    PlateEdit::Remove(id),
                    now,
                );
                s.cad.as_mut().unwrap().error = result.err();
                host.host_mark_dirty();
                return true;
            }
        }
        return false;
    }
    let cad = state.cad.as_mut().unwrap();
    cad.error = None;
    let mode = cad.part.mode;
    let event = match key {
        "Escape" | "F4" => Input::Open,
        "Enter" => Input::Apply,
        "Backspace" => {
            cad.part.input.pop();
            host.host_mark_dirty();
            return true;
        }
        "Delete" if mode != Mode::Define => Input::Remove,
        "a" | "A" if mode == Mode::Define => Input::All,
        "Delete" => Input::Clear,
        "F2" | "F6" => return false,
        _ if key.len() == 1 && cad.part.enter_char(key.chars().next().unwrap()) => {
            host.host_mark_dirty();
            return true;
        }
        _ if mode == Mode::Define => return true,
        _ => Input::Mode(match key.to_ascii_uppercase().as_str() {
            "S" => Mode::Size,
            "H" => Mode::Hole,
            "W" => Mode::Window,
            "G" => Mode::Grid,
            "I" => Mode::Pattern,
            "U" => Mode::Unlink,
            _ => return true,
        }),
    };
    act(host, event);
    true
}

fn highlight(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    full: Rect,
    b: &Board,
    cad: &CadSession,
    t: &Theme,
) {
    let panel = &cad.part;
    let view = state.viewport;
    let at = |p: Point| {
        full.origin + P::new(view.pan_x, view.pan_y) + b.to_document(p).as_vec2() * view.zoom
    };
    for obj in b.objects(state) {
        let color = if panel.picks.first() == Some(&obj.id) || obj.id == state.selection.anchor {
            t.primary
        } else if panel.picks.contains(&obj.id) {
            Color::rgb_u8(10, 173, 126)
        } else {
            continue;
        };
        for edge in obj.shape.edges() {
            match edge {
                Entity::Line { start, end } => {
                    cx.backend.stroke_line(at(start), at(end), color, 2.5)
                }
                Entity::Circle { center, radius } => {
                    let c = at(center);
                    let r = radius as f32 * b.units_per_mm() as f32 * view.zoom;
                    cx.backend.stroke_oval(
                        Rect::xywh(c.x - r, c.y - r, 2. * r, 2. * r),
                        color,
                        2.5,
                    );
                }
                _ => {}
            }
        }
    }
}

pub(super) fn paint(
    cx: &mut PaintCx<'_>,
    state: &EditorState,
    full: Rect,
    t: &Theme,
    cad: &CadSession,
) {
    let panel = &cad.part;
    let Some(b) = cad.board(state) else { return };
    if !panel.open {
        if cad.view.open && state.selection.anchor.is_real() {
            highlight(cx, state, full, &b, cad, t);
        }
        return;
    }
    let r = region(full);
    let tr = |s| translate(&state.editor_ui, s);
    let plate = b.plate(state);
    highlight(cx, state, full, &b, cad, t);
    cx.backend.fill_round_rect(r, 12., t.popover);
    cx.backend.stroke_round_rect(r, 12., t.border, 1.);
    let pos = |y| r.origin + P::new(r.size.x * 0.5, y);
    let w = r.size.x - 20.;
    label(
        cx,
        pos(20.),
        w - 52.,
        &format!("{}   ·   mm", tr("cad.part")),
        t.foreground,
    );
    let info = match &plate {
        Ok(None) if panel.picks.is_empty() => tr("cad.partPick").into(),
        Ok(None) => format!("{}   ·   {}", tr("cad.partCuts"), panel.picks.len() - 1),
        Ok(Some(p)) => format!(
            "{} × {} × {}   ·   #{}",
            super::paint::number(p.size().x),
            super::paint::number(p.size().y),
            super::paint::number(p.thickness),
            p.cuts.len()
        ),
        Err(_) => tr("cad.partMissing").into(),
    };
    label(cx, pos(44.), w, &info, t.primary);
    let current = plate.as_ref().ok().and_then(|p| p.as_ref()).map(|p| {
        let values = [p.size().x, p.size().y, p.thickness].map(super::paint::number);
        values.join(",")
    });
    let example = match panel.mode {
        Mode::Define => "3",
        Mode::Size => current.as_deref().unwrap_or("W,H,T"),
        Mode::Hole => "20,20,4",
        Mode::Window => "40,25,24,12",
        Mode::Grid => "2,2,6,6,3.2",
        Mode::Pattern => "6,6,3.2",
        Mode::Unlink => "",
    };
    label(cx, pos(168.), w, panel.fields(), t.muted_foreground);
    let field = Rect::xywh(r.origin.x + 10., r.origin.y + 183., w, 34.);
    cx.backend.stroke_round_rect(field, 6., t.primary, 1.);
    let empty = panel.input.is_empty();
    let text = if panel.mode == Mode::Unlink {
        tr("cad.partUnlink")
    } else if empty {
        example
    } else {
        &panel.input
    };
    label(
        cx,
        pos(200.),
        w - 10.,
        text,
        if empty {
            t.muted_foreground
        } else {
            t.foreground
        },
    );
    for entry in entries(cad, r) {
        let rect = entry.rect;
        let hover = cad.pointer.is_some_and(|p| rect.contains(P::from_array(p)));
        cx.backend.fill_round_rect(
            rect,
            6.,
            if entry.active {
                t.primary
            } else if hover {
                t.button_hover
            } else {
                t.popover
            },
        );
        if !entry.active && entry.title != "×" {
            cx.backend.stroke_round_rect(rect, 6., t.border, 1.)
        }
        let text = if entry.title == "×" {
            "×"
        } else {
            tr(entry.title)
        };
        label(
            cx,
            rect.origin + rect.size * 0.5,
            rect.size.x - 6.,
            text,
            if entry.active {
                t.primary_foreground
            } else {
                t.foreground
            },
        )
    }
}
