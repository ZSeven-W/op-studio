use super::*;
use op_editor_core::{NodeId, Tool};
use serde_json::{json, Value};
use std::io::{Read, Write};

fn orders() -> EditorState {
    let doc = op_pen_loader::load_canonical(r#"{"version":"1.0","children":[],"pages":[
        {"id":"orders","name":"Orders","children":[{"id":"search","type":"rectangle","width":60,"height":30}]},
        {"id":"shipping","name":"Shipping","children":[{"id":"ship","type":"rectangle","name":"Ship","width":60,"height":30}]},
        {"id":"refunds","name":"Refunds","children":[]}
    ]}"#).unwrap().value;
    let mut state = EditorState::new();
    state.replace_document(doc);
    state.set_single_selection(NodeId::new("search"));
    state.viewport.zoom = 1.25;
    state.tool = Tool::Hand;
    state
}

fn request(server: &mut McpLiveServer, state: &mut EditorState, name: &str, args: Value) -> Value {
    let port = server.port();
    let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}).to_string();
    let client = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        serde_json::from_str::<Value>(response.split_once("\r\n\r\n").unwrap().1).unwrap()
    });
    while !client.is_finished() {
        server.pump(state);
        std::thread::sleep(Duration::from_millis(1));
    }
    client.join().unwrap()
}

fn call(server: &mut McpLiveServer, state: &mut EditorState, name: &str, args: Value) -> Value {
    let reply = request(server, state, name, args);
    assert!(
        reply.get("error").is_none() && reply["result"]["isError"] != true,
        "{name}: {reply}"
    );
    let content = &reply["result"]["content"][0]["text"];
    serde_json::from_str(content.as_str().unwrap_or_default()).unwrap_or_else(|_| content.clone())
}

#[test]
fn page_relative_writes_and_undo_keep_both_views_independent() {
    let mut state = orders();
    let mut server = McpLiveServer::start(0).unwrap();
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"shipping"}),
    );
    assert_eq!(state.ui.active_page_index, 0);
    call(
        &mut server,
        &mut state,
        "set_selection",
        json!({"node_id":"ship"}),
    );
    call(
        &mut server,
        &mut state,
        "set_viewport",
        json!({"pan_x":"75","zoom_percent":"70"}),
    );
    call(
        &mut server,
        &mut state,
        "set_active_tool",
        json!({"tool":"rect"}),
    );
    let viewport = call(&mut server, &mut state, "get_viewport", json!({}));
    assert_eq!(viewport["zoom_percent"], "70", "{viewport}");
    assert_eq!(viewport["pan_x"], "75");
    assert_eq!(
        server
            .view
            .snapshot(&mut state, server.current_document_epoch(), Source::Agent)
            .unwrap()
            .tool,
        Tool::Rect
    );
    assert_eq!(state.viewport.zoom, 1.25);
    assert_eq!(state.viewport.pan_x, 0.);
    assert_eq!(state.tool, Tool::Hand);
    assert_eq!(state.selection.anchor, NodeId::new("search"));
    assert!(!state.history.can_undo());
    let user = call(
        &mut server,
        &mut state,
        "get_selection",
        json!({"source":"user"}),
    );
    assert_eq!(user["activePageId"], "orders", "{user}");
    assert_eq!(user["selectedIds"], json!(["search"]));
    state.set_active_page(2);
    let agent = call(&mut server, &mut state, "get_selection", json!({}));
    assert_eq!(agent["activePageId"], "shipping");
    assert_eq!(agent["selectedIds"], json!(["ship"]));
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert_eq!(pages["activePageIndex"], 1);
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"node_id":"ship","name":"Shipped"}),
    );
    let shipping_name = |state: &EditorState| {
        state.doc.pages.as_ref().unwrap()[1].children[0]
            .base()
            .name
            .clone()
    };
    assert_eq!(shipping_name(&state).as_deref(), Some("Shipped"));
    assert_eq!(state.ui.active_page_index, 2);
    assert!(state.selection.is_empty());
    assert!(state.undo());
    assert_eq!(shipping_name(&state).as_deref(), Some("Ship"));
    assert_eq!(state.ui.active_page_index, 2);
    assert!(state.redo());
    assert_eq!(state.ui.active_page_index, 2);
    server.stop();
}

fn themed_canvas() -> EditorState {
    let doc = op_pen_loader::load_canonical(
        r##"{
        "version":"1.2",
        "themes":{"Mode":["Blue","Green","Red"]},
        "variables":{"brand":{"type":"color","value":[
            {"value":"#0000ff","theme":{"Mode":"Blue"}},
            {"value":"#00ff00","theme":{"Mode":"Green"}},
            {"value":"#ff0000","theme":{"Mode":"Red"}}
        ]}},
        "children":[{"id":"card","type":"frame","width":40,"height":40,
            "fill":[{"type":"solid","color":"$brand"}]}]
    }"##,
    )
    .unwrap()
    .value;
    let mut state = EditorState::from_document(doc);
    assert!(state.set_active_axis_value("Mode", "Blue"));
    state
}

fn screenshot_color(server: &mut McpLiveServer, state: &mut EditorState) -> [u8; 3] {
    use base64::Engine as _;
    let reply = request(server, state, "get_screenshot", json!({"nodeId":"card"}));
    let content = reply["result"]["content"].as_array().unwrap();
    let encoded = content.iter().find(|part| part["type"] == "image").unwrap()["data"]
        .as_str()
        .unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let center =
        (info.height / 2 * info.width + info.width / 2) as usize * info.color_type.samples();
    pixels[center..center + 3].try_into().unwrap()
}

#[test]
fn theme_preview_and_screenshot_are_private_but_variable_edits_are_shared() {
    let mut state = themed_canvas();
    let mut server = McpLiveServer::start(0).unwrap();
    let revision = state.revision;
    call(
        &mut server,
        &mut state,
        "set_active_axis_value",
        json!({"axis":"Mode","value":"Green"}),
    );
    assert_eq!(state.ui.variables.active_theme["Mode"], "Blue");
    assert_eq!(state.revision, revision);
    assert!(state.set_active_axis_value("Mode", "Red"));
    let agent = call(&mut server, &mut state, "get_active_theme", json!({}));
    assert_eq!(agent["active"]["Mode"], "Green");
    assert_eq!(screenshot_color(&mut server, &mut state), [0, 255, 0]);
    call(
        &mut server,
        &mut state,
        "set_variable_color",
        json!({"name":"brand","hex":"#ffff00"}),
    );
    assert_eq!(
        state.resolve_color_variable_hex("brand").as_deref(),
        Some("#ff0000")
    );
    assert_eq!(screenshot_color(&mut server, &mut state), [255, 255, 0]);
    assert!(state.set_active_axis_value("Mode", "Green"));
    assert_eq!(
        state.resolve_color_variable_hex("brand").as_deref(),
        Some("#ffff00")
    );
    call(
        &mut server,
        &mut state,
        "cycle_active_axis_value",
        json!({"axis":"Mode"}),
    );
    assert_eq!(state.ui.variables.active_theme["Mode"], "Green");
    assert_eq!(screenshot_color(&mut server, &mut state), [255, 0, 0]);
    server.stop();
}

#[test]
fn replacing_themes_drops_stale_values_and_shared_view_still_tracks_changes() {
    let mut state = themed_canvas();
    let mut server = McpLiveServer::start(0).unwrap();
    call(
        &mut server,
        &mut state,
        "cycle_active_axis_value",
        json!({"axis":"Mode"}),
    );
    call(
        &mut server,
        &mut state,
        "set_themes",
        json!({"themes":{"Mode":["Green","Red"]},"replace":true}),
    );
    assert!(!state.ui.variables.active_theme.contains_key("Mode"));
    let agent = call(&mut server, &mut state, "get_active_theme", json!({}));
    assert_eq!(agent["active"]["Mode"], "Green");
    state.set_themes_bulk(
        std::collections::BTreeMap::from([("Mode".into(), vec!["Red".into()])]),
        true,
    );
    let agent = call(&mut server, &mut state, "get_active_theme", json!({}));
    assert_eq!(agent["active"], json!({}));
    state.editor_ui.agent_settings.mcp_shared_view = true;
    server.pump(&mut state);
    call(
        &mut server,
        &mut state,
        "set_active_axis_value",
        json!({"axis":"Mode","value":"Red"}),
    );
    assert_eq!(state.ui.variables.active_theme["Mode"], "Red");
    server.stop();
}

#[test]
fn sharing_is_reversible_and_another_document_starts_fresh() {
    let mut state = orders();
    let mut server = McpLiveServer::start(0).unwrap();
    state.editor_ui.agent_settings.mcp_shared_view = true;
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"shipping"}),
    );
    assert_eq!(state.ui.active_page_index, 1);
    call(
        &mut server,
        &mut state,
        "set_viewport",
        json!({"zoom_percent":"85"}),
    );
    assert_eq!(state.viewport.zoom, 0.85);
    state.editor_ui.agent_settings.mcp_shared_view = false;
    server.pump(&mut state);
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"index":"2"}),
    );
    assert_eq!(state.ui.active_page_index, 1);
    let user = call(
        &mut server,
        &mut state,
        "get_selection",
        json!({"source":"user"}),
    );
    assert_eq!(user["activePageId"], "shipping");
    server.sync_host_document_epoch(8);
    state = orders();
    let agent = call(
        &mut server,
        &mut state,
        "get_selection",
        json!({"source":"agent"}),
    );
    assert_eq!(agent["activePageId"], "orders");
    let invalid = request(
        &mut server,
        &mut state,
        "get_selection",
        json!({"source":"invalid"}),
    );
    assert!(invalid.to_string().contains("source must be"), "{invalid}");
    server.stop();
}

#[test]
fn stable_page_survives_reordering_and_missing_page_needs_explicit_recovery() {
    let mut state = orders();
    let mut server = McpLiveServer::start(0).unwrap();
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"shipping"}),
    );
    assert!(state.reorder_page(1, 2));
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert_eq!(pages["activePageIndex"], 2);
    assert!(state.remove_page(2));
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert!(pages["activePageIndex"].is_null());
    let rejected = request(
        &mut server,
        &mut state,
        "update_node",
        json!({"node_id":"search","name":"Wrong page"}),
    );
    assert!(rejected["error"]["message"]
        .as_str()
        .unwrap()
        .contains("set_active_page"));
    assert!(state.active_children()[0].base().name.is_none());
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"refunds"}),
    );
    let agent = call(&mut server, &mut state, "get_selection", json!({}));
    assert_eq!(agent["activePageId"], "refunds");
    assert_eq!(state.ui.active_page_index, 0);
    server.stop();
}
