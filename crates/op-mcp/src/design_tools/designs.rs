//! Public, self-contained design references. Search serializes only the
//! summary fields. A pattern and editable example require an exact ID.
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::Args;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Design {
    id: String,
    category: String,
    name: String,
    description: String,
    use_cases: String,
    #[serde(skip_serializing)]
    pattern: Pattern,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pattern {
    action: String,
    inputs: Vec<String>,
    sequence: Vec<String>,
    avoid: Vec<String>,
    palette: String,
    typography: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    mobile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interactions: Option<Vec<String>>,
}

static INDEX: LazyLock<Vec<Design>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("designs.json")).expect("valid bundled design index")
});

pub(super) const MONOGRAPH: &str = "monograph-deck";

pub(super) fn example() -> Value {
    serde_json::from_str(include_str!("monograph-deck.op")).expect("valid bundled slide example")
}

pub(super) fn categories() -> Vec<&'static str> {
    ["web-studio", "pro-deck"]
        .into_iter()
        .chain(INDEX.iter().map(|item| item.id.as_str()))
        .collect()
}

pub(super) fn search(args: &Args) -> Value {
    let scope = args.get("category");
    let query = args
        .get("query")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let mut hits = Vec::new();
    for item in INDEX.iter() {
        if scope.is_some_and(|s| s != &item.category && s != &item.id) {
            continue;
        }
        let keywords = [
            &item.id,
            &item.category,
            &item.name,
            &item.description,
            &item.use_cases,
        ]
        .map(|s| s.to_lowercase());
        if query
            .split_whitespace()
            .all(|term| keywords.iter().any(|s| s.contains(term)))
        {
            hits.push(item);
        }
    }
    json!({"count":hits.len(), "items":hits})
}

pub(super) fn get(id: &str) -> Result<Value, String> {
    let item = INDEX
        .iter()
        .find(|d| d.id == id)
        .ok_or("Unknown design id")?;
    let mut result = json!(item);
    result["pattern"] = json!(item.pattern);
    if id == MONOGRAPH {
        result["pattern"]["document"] = example();
    }
    Ok(result)
}

pub(super) fn guide(category: &str) -> Value {
    let specific = INDEX.iter().find(|item| item.id == category);
    let mut guide = match specific.map_or(category, |item| &item.category) {
        "web-studio" => json!({
            "layout":"Show the product, customer outcome and one primary action in the first view.",
            "typography":"Keep prices aligned with tabular figures. Verify the loaded fonts and fallback glyphs.",
            "palette":"Check text and focus contrast across active, hover and error states.",
            "charts":"Show the baseline, unit, period and source beside each measured result.",
            "checks":["Test keyboard, touch, narrow layouts and recovery after an error.",
                      "Confirm orders and appointments only after the service succeeds."]
        }),
        "pro-deck" => json!({
            "layout":"Use 16:9 slides. Give each claim one focal figure, example or diagram.",
            "typography":"Keep text editable. Inspect the longest label at presentation size.",
            "palette":"Use a quiet surface and one accent for the comparison that matters.",
            "charts":"Label marks directly. Check totals, units and sources. Start bar charts at zero.",
            "checks":["Read the sequence of titles as a summary.", "Verify contrast and clipping in the exported slides."]
        }),
        _ => unreachable!("category validated against the index"),
    };
    guide["category"] = json!(category);
    if let Some(item) = specific {
        let pattern = &item.pattern;
        guide["layout"] = json!(pattern.sequence[0]);
        let mut details = json!(pattern);
        for key in [
            "typography",
            "palette",
            "avoid",
            "action",
            "mobile",
            "interactions",
        ] {
            if let Some(value) = details.get_mut(key) {
                guide[key] = value.take();
            }
        }
    }
    guide
}
