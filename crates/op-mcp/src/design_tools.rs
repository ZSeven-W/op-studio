//! Optional read-only design references for the full MCP catalog.
//! Set OPENPENCIL_DESIGN_SUITE=1 before launch. Discovery, ToolSearch and
//! dispatch share one immutable inventory. No caller-supplied file paths.
use std::collections::BTreeMap;
use std::sync::LazyLock;

use op_editor_core::EditorState;
use serde_json::{json, Value};

use crate::{McpTool, ToolErrorCode, ToolOutcome};

mod boards;
mod deck;
mod designs;
#[cfg(test)]
mod tests;

type Args = BTreeMap<String, String>;

#[derive(Clone, Copy)]
enum Kind {
    Search,
    Guide,
    Get,
    Manifest,
    Deck,
}

const ALL: &[Kind] = &[
    Kind::Search,
    Kind::Guide,
    Kind::Get,
    Kind::Manifest,
    Kind::Deck,
];

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Search => "search_designs",
            Self::Guide => "design_guide",
            Self::Get => "get_design",
            Self::Manifest => "export_asset_manifest",
            Self::Deck => "deck_lint",
        }
    }

    fn descriptor(self) -> DesignTool {
        let category = json!({"type":"string","enum":designs::categories()});
        let text = json!({"type":"string","minLength":1,"maxLength":180});
        let (description, properties, required): (_, _, &[&str]) = match self {
            Self::Search => (
                "List public designs by category or all whitespace-separated search terms. Pass an exact result id to get_design.",
                json!({"query":text,"category":category}),
                &[],
            ),
            Self::Guide => (
                "Read layout, typography, palette and review guidance for a category or design id.",
                json!({"category":category}),
                &["category"],
            ),
            Self::Get => (
                "Read a reusable pattern by exact id from search_designs.",
                json!({"id":text}),
                &["id"],
            ),
            Self::Manifest => (
                "Read resolved board geometry, text, color tokens and landscape/portrait transforms. Defaults to top-level frames and groups on the active page.",
                json!({"pageId":text,"nodeId":text}),
                &[],
            ),
            Self::Deck => (
                "Review visible slide frames and groups in document order. Check geometry, titles, text density, overflow and adjacent layouts. Defaults to all pages.",
                json!({
                    "pageId":text,
                    "boardIds":{"type":"array","minItems":1,"uniqueItems":true,"items":text},
                    "templateId":{"type":"string","enum":[designs::MONOGRAPH],"description":"Check the board count and dimensions of this complete slide example."},
                    "strict_daylight":{"type":"boolean","default":true,"description":"Warn on dark backgrounds."}
                }),
                &[],
            ),
        };
        let schema = json!({
            "name":self.name(), "description":description, "annotations":{"readOnlyHint":true},
            "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}
        }).to_string();
        DesignTool {
            kind: self,
            schema,
            properties,
            required,
        }
    }
}

/// An enabled entry. Construction stays private so callers cannot register
/// individual handlers outside the process-wide opt-in.
pub struct DesignTool {
    kind: Kind,
    schema: String,
    properties: Value,
    required: &'static [&'static str],
}

fn inventory(setting: Option<&str>) -> &'static [DesignTool] {
    static TOOLS: LazyLock<Vec<DesignTool>> =
        LazyLock::new(|| ALL.iter().map(|kind| kind.descriptor()).collect());
    if setting == Some("1") {
        &TOOLS
    } else {
        &[]
    }
}

pub fn enabled() -> &'static [DesignTool] {
    static ENABLED: LazyLock<&[DesignTool]> =
        LazyLock::new(|| inventory(std::env::var("OPENPENCIL_DESIGN_SUITE").ok().as_deref()));
    *ENABLED
}

// Check types before the flat MCP argument map loses the original JSON
// token. In particular, reject filePath before host file routing, including
// when an unknown tool is called with discovery switched off.
pub(crate) fn wire_arg_allowed(tool: &str, key: &str, first: u8) -> bool {
    if !ALL.iter().any(|kind| kind.name() == tool) {
        return true;
    }
    match (tool, key) {
        (_, "filePath") => false,
        ("deck_lint", "boardIds") => first == b'[',
        ("deck_lint", "strict_daylight") => matches!(first, b't' | b'f'),
        _ => first == b'"',
    }
}

impl DesignTool {
    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }

    fn validate(&self, args: &Args) -> Result<(), String> {
        for name in self.required {
            if !args.contains_key(*name) {
                return Err(format!("Missing {name}"));
            }
        }
        for (key, value) in args {
            let field = self.properties.get(key).ok_or("Unknown argument")?;
            if field["type"] == "string" && (value.trim().is_empty() || value.chars().count() > 180)
            {
                return Err(format!("Expected 1 to 180 characters for {key}"));
            }
            if let Some(choices) = field["enum"].as_array() {
                if !choices.iter().any(|s| s == value) {
                    return Err(format!("Unknown {key}"));
                }
            }
        }
        Ok(())
    }

    /// Only board tools snapshot document state. Every handler can produce
    /// JSON or a validation error, never an editor command.
    pub fn snapshot(&'static self, state: &EditorState) -> impl McpTool {
        let read: Reader = match self.kind {
            Kind::Search => Box::new(|args| Ok(designs::search(args))),
            Kind::Guide => Box::new(|args| Ok(designs::guide(&args["category"]))),
            Kind::Get => Box::new(|args| designs::get(&args["id"])),
            Kind::Manifest => {
                let state = state.clone();
                Box::new(move |args| boards::manifest(&state, args))
            }
            Kind::Deck => {
                let state = state.clone();
                Box::new(move |args| deck::lint(&state, args))
            }
        };
        Snapshot { tool: self, read }
    }
}

type Reader = Box<dyn Fn(&Args) -> Result<Value, String> + Send + Sync>;

struct Snapshot {
    tool: &'static DesignTool,
    read: Reader,
}

impl McpTool for Snapshot {
    fn name(&self) -> &str {
        self.tool.name()
    }

    fn call(&self, args: &Args) -> ToolOutcome {
        match self.tool.validate(args).and_then(|()| (self.read)(args)) {
            Ok(value) => ToolOutcome::OkJson(value.to_string()),
            Err(message) => ToolOutcome::Err(ToolErrorCode::InvalidArgument, message),
        }
    }
}
