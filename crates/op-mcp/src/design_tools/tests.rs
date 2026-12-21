use super::*;
use crate::{parse_tool_call, ToolRegistry, ToolResponse};

fn registry(setting: Option<&str>) -> ToolRegistry {
    registry_with_state(setting, &EditorState::new())
}

fn registry_with_state(setting: Option<&str>, state: &EditorState) -> ToolRegistry {
    let mut registry = ToolRegistry::default();
    for tool in inventory(setting) {
        registry.register(Box::new(tool.snapshot(state)));
    }
    registry
}

fn call(registry: &ToolRegistry, name: &str, args: Value) -> ToolResponse {
    let request = json!({"id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    registry.dispatch(parse_tool_call(&request.to_string()).unwrap())
}

fn read(registry: &ToolRegistry, name: &str, args: Value) -> Value {
    match call(registry, name, args) {
        ToolResponse::Ok {
            command: None,
            json: Some(data),
            ..
        } => serde_json::from_str(&data).unwrap(),
        outcome => panic!("{outcome:?}"),
    }
}

#[test]
fn disabled_means_no_discovery_or_dispatch() {
    for setting in [None, Some("0"), Some("true")] {
        assert!(inventory(setting).is_empty());
        let registry = registry(setting);
        for kind in ALL {
            assert!(matches!(
                call(&registry, kind.name(), json!({})),
                ToolResponse::Err {
                    code: ToolErrorCode::UnknownTool,
                    ..
                }
            ));
        }
    }
    let descriptors = inventory(Some("1"));
    assert_eq!(
        descriptors.iter().map(DesignTool::name).collect::<Vec<_>>(),
        [
            "search_designs",
            "design_guide",
            "get_design",
            "export_asset_manifest",
            "deck_lint"
        ]
    );
    for tool in descriptors {
        let schema: Value = serde_json::from_str(tool.schema()).unwrap();
        assert_eq!(schema["name"], tool.name());
        assert_eq!(schema["annotations"]["readOnlyHint"], true);
        assert_eq!(schema["inputSchema"]["additionalProperties"], false);
    }
}

fn check_fields(value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                assert!(!matches!(
                    key.as_str(),
                    "root" | "path" | "aliases" | "url" | "src"
                ));
                check_fields(value);
            }
        }
        Value::Array(values) => values.iter().for_each(check_fields),
        Value::String(text) => {
            assert!(!text.contains("../") && !text.starts_with('/') && !text.contains("://"))
        }
        _ => {}
    }
}

#[test]
fn public_index_is_closed_and_search_returns_only_summaries() {
    let registry = registry(Some("1"));
    let hits = read(&registry, "search_designs", json!({}));
    assert_eq!(
        hits["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "saas-flagship-launch",
            "b2b-enterprise-solution",
            "agency-commercial-redesign",
            "ai-workspace-pricing-hub",
            "single-product-commerce",
            "local-premium-booking",
            "monograph-deck"
        ]
    );
    check_fields(&hits);
    for hit in hits["items"].as_array().unwrap() {
        let id = &hit["id"];
        assert!(hit.get("pattern").is_none());
        let item = read(&registry, "get_design", json!({"id":id}));
        let guide = read(&registry, "design_guide", json!({"category":id}));
        assert_eq!(item["id"], *id);
        assert_eq!(guide["layout"], item["pattern"]["sequence"][0]);
        assert!(guide["typography"].is_string());
        assert_eq!(
            item["pattern"]["document"].is_object(),
            id == designs::MONOGRAPH
        );
        check_fields(&item);
        check_fields(&guide);
    }
    for (category, count) in [("web-studio", 6), ("pro-deck", 1)] {
        assert_eq!(
            read(&registry, "search_designs", json!({"category":category}))["count"],
            count
        );
        check_fields(&read(
            &registry,
            "design_guide",
            json!({"category":category}),
        ));
    }
    let hits = read(&registry, "search_designs", json!({"query":"SAAS 定价"}));
    assert_eq!(hits["items"][0]["id"], "ai-workspace-pricing-hub");
    for query in ["unlisted-example", "unlisted-example SaaS", "user:custom"] {
        assert_eq!(
            read(&registry, "search_designs", json!({"query":query})),
            json!({"count":0,"items":[]})
        );
    }
}

#[test]
fn reject_unknown_arguments_ids_and_wrong_wire_types() {
    let registry = registry(Some("1"));
    for (tool, args) in [
        ("get_design", json!({})),
        ("get_design", json!({"id":"Monograph-deck"})),
        ("get_design", json!({"id":"user:monograph-deck"})),
        ("get_design", json!({"id":"monograph-deck","extra":"yes"})),
        ("design_guide", json!({"category":"other"})),
        (
            "design_guide",
            json!({"category":"web-studio","path":"book"}),
        ),
        ("search_designs", json!({"query":"   "})),
        ("search_designs", json!({"category":"unlisted"})),
        ("search_designs", json!({"query":"x".repeat(181)})),
        ("search_designs", json!({"root":"assets"})),
    ] {
        assert!(matches!(
            call(&registry, tool, args),
            ToolResponse::Err {
                code: ToolErrorCode::InvalidArgument,
                ..
            }
        ));
    }
    for args in [
        json!({"filePath":"elsewhere.op"}),
        json!({"query":3}),
        json!({"query":[]}),
    ] {
        assert!(parse_tool_call(
            &json!({"id":1,"method":"search_designs","params":args}).to_string()
        )
        .is_none());
    }
}

fn state(doc: Value) -> EditorState {
    EditorState::from_document(
        op_pen_loader::load_canonical(&doc.to_string())
            .unwrap()
            .value,
    )
}

fn board_state() -> EditorState {
    state(json!({
        "version":"1.1","children":[],"variables":{"ink":{"type":"color","value":"#123456"}},
        "pages":[
            {"id":"main","name":"Main","children":[
                {"id":"slide","type":"frame","width":1920,"height":1080,"x":20,"y":10,
                 "fill":[{"type":"solid","color":"#101010"}],"children":[
                    {"id":"nest","type":"frame","x":90,"y":80,"width":1700,"height":800,"children":[
                        {"id":"title","role":"headline","type":"text","content":"Annual results","x":10,"y":10,"width":600,"height":100,"fontSize":52},
                        {"id":"sub","name":"Subtitle","type":"text","content":"Summary","x":10,"y":200,"fontSize":68,"width":800,"height":100},
                        {"id":"over","type":"text","x":1760,"y":350,"fontSize":24,"width":200,"height":30,"content":"a".repeat(361)},
                        {"id":"invisible","type":"text","visible":false,"content":"Hidden","fontSize":160}
                    ]}
                ]},
                {"id":"blank","type":"frame","width":1920,"height":1080,"children":[]},
                {"id":"decoration","type":"rectangle","width":80,"height":40},
                {"id":"hidden","type":"frame","visible":false,"width":1800,"height":800,"children":[
                    {"id":"inside","type":"frame","width":900,"height":600}]}
            ]},
            {"id":"notes","name":"Notes","children":[
                {"id":"auto","type":"frame","width":600,"height":800,"layout":"vertical","padding":60,"children":[
                    {"id":"text","name":"title","type":"text","content":"Agenda","width":"fill_container","height":80,"fontSize":36}]}
            ]}
        ]
    }))
}

fn issues(board: &Value) -> Vec<&str> {
    board["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| {
            assert!(issue["fix"].is_string() && issue["nodeId"].is_string());
            issue["code"].as_str().unwrap()
        })
        .collect()
}

#[test]
fn manifest_uses_active_page_resolved_geometry_and_visible_layers() {
    let mut state = board_state();
    let registry = registry_with_state(Some("1"), &state);
    let manifest = read(&registry, "export_asset_manifest", json!({}));
    assert_eq!(manifest["colorTokens"]["ink"], "#123456");
    assert_eq!(manifest["boards"].as_array().unwrap().len(), 2);
    let board = &manifest["boards"][0];
    assert_eq!(board["pageId"], "main");
    assert_eq!(board["originPx"], json!([20., 10.]));
    assert_eq!(board["targets"][0]["aspect"], "16:9");
    assert_eq!(board["targets"][1]["aspect"], "9:16");
    assert_eq!(board["layers"].as_array().unwrap().len(), 5);
    assert_eq!(board["layers"][2]["parentId"], "nest");
    assert_eq!(
        board["layers"][2]["boundsPx"],
        json!([100., 90., 600., 100.])
    );
    let clipped = &board["layers"][4]["bbox"];
    assert!((clipped[0].as_f64().unwrap() + clipped[2].as_f64().unwrap() - 1.).abs() < 1e-6);
    let nested = read(
        &registry,
        "export_asset_manifest",
        json!({"pageId":"main","nodeId":"nest"}),
    );
    assert_eq!(
        nested["boards"][0]["layers"][1]["boundsPx"],
        json!([10., 10., 600., 100.])
    );
    let second = read(
        &registry,
        "export_asset_manifest",
        json!({"pageId":"notes"}),
    );
    assert_eq!(
        second["boards"][0]["layers"][1]["boundsPx"],
        json!([60., 60., 480., 80.])
    );
    state.ui.active_page_index = 1;
    assert_eq!(
        read(
            &registry_with_state(Some("1"), &state),
            "export_asset_manifest",
            json!({})
        ),
        second
    );
}

#[test]
fn lint_follows_document_order_and_reports_actionable_issues() {
    let registry = registry_with_state(Some("1"), &board_state());
    let report = read(
        &registry,
        "deck_lint",
        json!({"pageId":"main","boardIds":["blank","slide"]}),
    );
    assert_eq!(report["ghostDeck"], json!(["Annual results", ""]));
    let first = issues(&report["boards"][0]);
    for code in [
        "density",
        "unsafe_bounds",
        "overflow_risk",
        "dark_background",
    ] {
        assert!(first.contains(&code), "{report}");
    }
    let second = issues(&report["boards"][1]);
    assert!(second.contains(&"empty_board") && second.contains(&"missing_title"));
    let relaxed = read(
        &registry,
        "deck_lint",
        json!({"boardIds":["slide"],"strict_daylight":false}),
    );
    assert!(!issues(&relaxed["boards"][0]).contains(&"dark_background"));
    assert_eq!(
        read(&registry, "deck_lint", json!({}))["ghostDeck"],
        json!(["Annual results", "", "Agenda"])
    );
}

#[test]
fn lint_accepts_the_public_example_and_validates_its_dimensions() {
    let mut example = designs::example();
    let args = json!({"templateId":designs::MONOGRAPH});
    let registry = registry_with_state(Some("1"), &state(example.clone()));
    let report = read(&registry, "deck_lint", args.clone());
    assert_eq!(report["passed"], true, "{report}");
    example["pages"][0]["children"][0]["width"] = json!(1280);
    let registry = registry_with_state(Some("1"), &state(example));
    let report = read(&registry, "deck_lint", args);
    assert!(issues(&report["boards"][0]).contains(&"board_size"));
}

#[test]
fn invalid_filters_do_not_return_partial_results() {
    let registry = registry_with_state(Some("1"), &board_state());
    for args in [
        json!({"boardIds":["slide","missing"]}),
        json!({"boardIds":["slide","slide"]}),
        json!({"boardIds":[]}),
        json!({"boardIds":[12]}),
        json!({"boardIds":[" "]}),
        json!({"boardIds":["decoration"]}),
        json!({"boardIds":["nest"]}),
        json!({"boardIds":["slide"],"pageId":"notes"}),
        json!({"pageId":"absent"}),
        json!({"boardIds":["hidden"]}),
        json!({"templateId":"unknown"}),
        json!({"templateId":designs::MONOGRAPH,"boardIds":["slide"]}),
        json!({"nodeId":"slide"}),
    ] {
        assert!(matches!(
            call(&registry, "deck_lint", args),
            ToolResponse::Err {
                code: ToolErrorCode::InvalidArgument,
                ..
            }
        ));
    }
    for args in [
        json!({"nodeId":"title"}),
        json!({"nodeId":"inside"}),
        json!({"nodeId":"slide","pageId":"notes"}),
        json!({"pageId":"absent"}),
        json!({"extra":"value"}),
    ] {
        assert!(matches!(
            call(&registry, "export_asset_manifest", args),
            ToolResponse::Err {
                code: ToolErrorCode::InvalidArgument,
                ..
            }
        ));
    }
    for tool in ["export_asset_manifest", "deck_lint"] {
        let empty = registry_with_state(Some("1"), &EditorState::new());
        assert!(matches!(
            call(&empty, tool, json!({})),
            ToolResponse::Err { .. }
        ));
    }
}

#[test]
fn only_declared_structured_arguments_are_accepted() {
    for (name, key, value) in [
        ("deck_lint", "boardIds", json!(["a"])),
        ("create_3d_scene", "scene", json!({})),
        ("update_3d_scene", "part", json!({})),
        ("update_3d_scene", "view", json!({})),
        ("get_screenshot", "nodeIds", json!([])),
        ("simulate_prototype", "tapIds", json!([])),
        ("simulate_prototype", "expectedRoutes", json!([])),
        ("set_prototype_connection", "routing", json!({})),
        ("upsert_flow_annotation", "routing", json!({})),
    ] {
        let wire = json!({"id":1,"method":name,"params":{(key):value}});
        assert_eq!(
            parse_tool_call(&wire.to_string()).unwrap().arguments[key],
            value.to_string()
        );
    }
    for args in [
        json!({"boardIds":"[]"}),
        json!({"boardIds":{}}),
        json!({"strict_daylight":"false"}),
        json!({"pageId":["main"]}),
    ] {
        assert!(
            parse_tool_call(&json!({"id":1,"method":"deck_lint","params":args}).to_string())
                .is_none()
        );
    }
}
