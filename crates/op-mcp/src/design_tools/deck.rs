//! Slide review uses visible, resolved document coordinates. Copy and wrapping
//! are heuristics, so every issue points to a layer and a suggested repair.
use super::boards::{self, text_role, Board, Layer, TextRole};
use super::{designs, Args};
use op_editor_core::EditorState;
use op_util::hex_color::{parse_hex_rgba_f32, HexOptions};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn lint(state: &EditorState, args: &Args) -> Result<Value, String> {
    let strict = args
        .get("strict_daylight")
        .map_or(Ok(true), |s| s.parse::<bool>())
        .map_err(|_| "strict_daylight must be a boolean")?;
    let mut selected = boards::select(state, args, true)?;
    if let Some(raw) = args.get("boardIds") {
        let ids: Vec<String> =
            serde_json::from_str(raw).map_err(|_| "boardIds must be a string array")?;
        let mut wanted: BTreeSet<_> = ids.iter().collect();
        if ids.is_empty()
            || ids
                .iter()
                .any(|id| id.trim().is_empty() || id.chars().count() > 180)
            || ids.len() != wanted.len()
        {
            return Err("Supply distinct non-empty boardIds".into());
        }
        selected.retain(|b| wanted.contains(&b.id));
        for b in &selected {
            if !wanted.remove(&b.id) {
                return Err(format!("Ambiguous boardId {}, specify pageId", b.id));
            }
        }
        if let Some(id) = wanted.first() {
            return Err(format!("No visible top-level board {id} on selected pages"));
        }
    }
    // The descriptor restricts templateId to the editable slide example.
    // Read its dimensions in page order, so the example is the single source
    // for the template contract as well as get_design.
    let template = if args.contains_key("templateId") {
        let example = designs::example();
        let slides = example["pages"][0]["children"]
            .as_array()
            .ok_or("Missing slide example")?;
        if selected.len() != slides.len() {
            return Err("Expected all boards of the selected template".into());
        }
        Some(
            slides
                .iter()
                .map(|slide| {
                    Ok([
                        slide["width"].as_f64().ok_or("Missing slide width")? as f32,
                        slide["height"].as_f64().ok_or("Missing slide height")? as f32,
                    ])
                })
                .collect::<Result<Vec<_>, String>>()?,
        )
    } else {
        None
    };
    let mut results = Vec::new();
    let mut ghost = Vec::new();
    let mut total = 0;
    let mut previous = Vec::new();
    for (i, board) in selected.iter().enumerate() {
        let signature = layout(board);
        let repeated = !signature.is_empty() && previous == signature;
        previous = signature;
        let (title, issues) = audit(
            board,
            strict,
            repeated,
            template.as_ref().map(|slides| slides[i]),
        );
        total += issues.len();
        ghost.push(title);
        results.push(json!({"id":board.id,"name":board.name,"pageId":board.page_id,
            "width":board.width,"height":board.height,"title":title,"passed":issues.is_empty(),"issues":issues}));
    }
    Ok(
        json!({"schema":"openpencil.deck-lint/v1","passed":total==0,"issueCount":total,
        "strict_daylight":strict,"templateId":args.get("templateId"),"ghostDeck":ghost,"boards":results}),
    )
}

fn full_bleed(b: &Board, layer: &Layer) -> bool {
    let [x, y, w, h] = layer.bounds_px;
    x <= 0. && y <= 0. && x + w >= b.width && y + h >= b.height
}

// Ignore copy, layer order and minor nudges. Compare the spatial arrangement
// of content on a coarse grid so differently worded clones still match.
fn layout(board: &Board) -> Vec<(&str, [i32; 4])> {
    let mut slots: Vec<_> = board
        .layers
        .iter()
        .skip(1)
        .filter(|l| !matches!(l.kind.as_str(), "frame" | "group") && !full_bleed(board, l))
        .map(|l| {
            let [x, y, w, h] = l.bounds_px;
            (
                l.kind.as_str(),
                [
                    x / board.width,
                    y / board.height,
                    w / board.width,
                    h / board.height,
                ]
                .map(|v| (v * 10.).round() as i32),
            )
        })
        .collect();
    slots.sort_unstable();
    slots
}

fn dark(layer: &Layer) -> bool {
    let Some([r, g, b, a]) = layer
        .fill
        .as_deref()
        .and_then(|s| parse_hex_rgba_f32(s, HexOptions::LENIENT))
    else {
        return false;
    };
    // Approximate apparent brightness over the white canvas, including alpha.
    (0.2126 * r + 0.7152 * g + 0.0722 * b) * a + (1. - a) < 0.4
}

// Only an explicitly authored solid page may opt into a full-ink print layout.
// Require an opaque, legible headline. The rule doesn't excuse covering layers.
fn print_ink(root: &Layer, title: Option<&Layer>) -> bool {
    fn luminance(layer: &Layer) -> Option<f32> {
        let [r, g, b, a] = parse_hex_rgba_f32(layer.fill.as_deref()?, HexOptions::LENIENT)?;
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        (a == 1. && !layer.image_fill)
            .then(|| 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b))
    }
    if root.role.as_deref() != Some("editorial-ink") {
        return false;
    }
    let (Some(bg), Some(fg)) = (luminance(root), title.and_then(luminance)) else {
        return false;
    };
    (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05) >= 3.
}

fn overflow(layer: &Layer, text: &str) -> bool {
    let [_, _, width, height] = layer.bounds_px;
    let size = layer.font_size;
    let leading = if layer.line_height > 0. {
        layer.line_height
    } else {
        1.2
    };
    let mut lines = 0.;
    for line in text.split('\n') {
        let em: f32 = line
            .chars()
            .map(|ch| if ch.is_ascii() { 0.52 } else { 1. })
            .sum();
        lines += (em * size / width.max(1.)).ceil().max(1.);
    }
    size + (lines - 1.) * size * leading > height + 1. || size > width
}

fn issue(layer: &Layer, code: &str, fix: &str) -> Value {
    json!({"code":code,"severity":"warning","nodeId":layer.id,"boundsPx":layer.bounds_px,"fix":fix})
}

fn audit(
    board: &Board,
    strict: bool,
    repeated: bool,
    template: Option<[f32; 2]>,
) -> (&str, Vec<Value>) {
    let root = &board.layers[0];
    let mut issues = Vec::new();
    let (mx, my, title_min, body_min) = (64., 48., 36., 22.);
    if board.layers.len() == 1 {
        issues.push(issue(
            root,
            "empty_board",
            "Add visible content or remove this board.",
        ));
    }
    if let Some([width, height]) = template {
        if board.width != width || board.height != height {
            issues.push(issue(
                root,
                "board_size",
                &format!("Restore {width} × {height}"),
            ));
        }
    } else {
        if (board.width / board.height - 16. / 9.).abs() > 0.005 {
            issues.push(issue(root, "aspect_ratio", "Reformat as a 16:9 slide."));
        }
        if board.width < 1280. || board.height < 720. {
            issues.push(issue(root, "board_size", "Use at least 1280 × 720 pixels."));
        }
    }
    if repeated {
        issues.push(issue(
            root,
            "repeated_layout",
            "Vary the focal point or layout from the preceding slide.",
        ));
    }
    let texts: Vec<_> = board
        .layers
        .iter()
        .filter(|l| l.text.as_deref().is_some_and(|t| !t.trim().is_empty()))
        .collect();
    let title = texts
        .iter()
        .copied()
        .filter(|l| text_role(l) != Some(TextRole::Subtitle))
        .max_by(|a, b| {
            (text_role(a) == Some(TextRole::Headline))
                .cmp(&(text_role(b) == Some(TextRole::Headline)))
                .then_with(|| a.font_size.total_cmp(&b.font_size))
                .then_with(|| b.bounds_px[1].total_cmp(&a.bounds_px[1]))
        });
    if strict && dark(root) && !print_ink(root, title) {
        issues.push(issue(
            root,
            "dark_background",
            "Use a light background or mark a high-contrast print slide as editorial-ink.",
        ));
    }
    if title.is_none() {
        issues.push(issue(
            root,
            "missing_title",
            "Add a descriptive title and name its layer title.",
        ));
    }
    let mut chars = 0;
    for layer in board.layers.iter().skip(1) {
        let [x, y, w, h] = layer.bounds_px;
        if full_bleed(board, layer) {
            if layer.image_fill || layer.kind == "image" {
                continue;
            }
            if strict && dark(layer) && matches!(layer.kind.as_str(), "rectangle" | "frame") {
                issues.push(issue(
                    layer,
                    "dark_background",
                    "Check this full-bleed dark layer against the daylight setting.",
                ));
            }
        }
        let container = matches!(layer.kind.as_str(), "frame" | "group")
            && layer.fill.is_none()
            && !layer.image_fill;
        if !container && (x < mx || y < my || x + w > board.width - mx || y + h > board.height - my)
        {
            issues.push(issue(
                layer,
                "unsafe_bounds",
                &format!("Allow {mx}px horizontal and {my}px vertical margins."),
            ));
        }
        let Some(text) = layer
            .text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        chars += text.chars().filter(|c| !c.is_whitespace()).count();
        let is_title =
            title.is_some_and(|l| l.id == layer.id) || text_role(layer) == Some(TextRole::Headline);
        if is_title && layer.font_size < title_min {
            issues.push(issue(
                layer,
                "title_size",
                &format!("Use a headline of at least {title_min}px."),
            ));
        } else if !is_title && layer.font_size < body_min {
            issues.push(issue(
                layer,
                "body_size",
                &format!("Set body text to at least {body_min}px."),
            ));
        }
        if overflow(layer, text) {
            issues.push(issue(
                layer,
                "overflow_risk",
                "Check wrapping and enlarge the text box or split the slide.",
            ));
        }
        if text.matches('·').count() >= 2 {
            issues.push(issue(
                layer,
                "dot_chain",
                "Group related labels with spacing.",
            ));
        }
        if text.contains(['✳', '✻', '✺', '✴', '✵', '✹', '✽', '❋', '✦', '✧']) {
            issues.push(issue(
                layer,
                "starburst",
                "Use type hierarchy to emphasize the key point.",
            ));
        }
        let lower = text.to_lowercase();
        if [
            "赋能",
            "重新定义",
            "引领未来",
            "开启新篇章",
            "颠覆性",
            "无限可能",
            "解锁未来",
            "点击此处",
            "占位文案",
            "待补充",
            "lorem ipsum",
            "your title here",
            "insert text",
            "unlock the power",
            "revolutionize",
            "game-changer",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            issues.push(issue(
                layer,
                "placeholder_copy",
                "Replace placeholder copy with a concrete claim and its source.",
            ));
        }
    }
    if texts.len() > 16 || chars > 360 {
        issues.push(issue(
            root,
            "density",
            "Split the slide or move supporting material into speaker notes.",
        ));
    }
    (
        title
            .and_then(|l| l.text.as_deref())
            .unwrap_or_default()
            .trim(),
        issues,
    )
}
