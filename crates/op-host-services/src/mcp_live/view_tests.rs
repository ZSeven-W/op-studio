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

fn paint_activity(state: &mut EditorState, now: u64) {
    use op_editor_ui::widgets::mcp_activity;
    let changed = mcp_activity::prepare(state, now, false);
    let scene = op_pen_loader::editor_state_to_active_page_layout_scene(state);
    mcp_activity::advance(
        state,
        &scene,
        op_editor_ui::Rect::xywh(200., 40., 900., 600.),
        now,
        changed,
    );
}

#[test]
fn follow_only_tracks_committed_edits_and_preserves_the_return_point() {
    use op_editor_core::mcp_activity::{Action, Canvas};
    use op_editor_ui::widgets::mcp_activity;
    let mut state = orders();
    state.editor_ui.home.visible = false;
    state.editor_ui.agent_settings.mcp_server.running = true;
    let original = Canvas::capture(&state);
    let mut server = McpLiveServer::start(0).unwrap();
    assert!(mcp_activity::open(&mut state, 700., 1));
    mcp_activity::activate(&mut state, Action::Follow, 1);
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"shipping"}),
    );
    call(
        &mut server,
        &mut state,
        "set_viewport",
        json!({"zoom_percent":"65"}),
    );
    call(
        &mut server,
        &mut state,
        "get_screenshot",
        json!({"nodeId":"ship"}),
    );
    paint_activity(&mut state, 500);
    assert_eq!(original, Canvas::capture(&state));
    assert!(!state.editor_ui.mcp_activity.has_edits);
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"node_id":"ship","name":"Shipped"}),
    );
    paint_activity(&mut state, 600);
    assert_eq!(state.ui.active_page_index, 1);
    assert_eq!(state.viewport.zoom, 1.25);
    assert!(state.editor_ui.mcp_activity.following);
    let shown = state.viewport;
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"node_id":"ship","x":"10"}),
    );
    paint_activity(&mut state, 710);
    assert_eq!(state.viewport, shown);
    assert_eq!(state.editor_ui.mcp_activity.due, Some(900));
    paint_activity(&mut state, 905);
    assert!(state.editor_ui.mcp_activity.flight.is_none());
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"node_id":"ship","x":"2500"}),
    );
    paint_activity(&mut state, 1350);
    assert!(state.editor_ui.mcp_activity.flight.is_some());
    paint_activity(&mut state, 1600);
    assert!(state.viewport.pan_x < -2000.);
    assert!(mcp_activity::escape(&mut state));
    assert!(!state.editor_ui.mcp_activity.following);
    assert_eq!(state.ui.active_page_index, 1);
    mcp_activity::activate(&mut state, Action::Return, 1650);
    assert_eq!(original, Canvas::capture(&state));
    assert_eq!(
        call(&mut server, &mut state, "get_selection", json!({}))["activePageId"],
        "shipping"
    );
    server.stop();
}

#[test]
fn follow_waits_for_first_and_later_edits_without_an_idle_timer() {
    use op_editor_core::mcp_activity::{Action, Canvas};
    use op_editor_ui::widgets::mcp_activity;
    let mut state = orders();
    state.editor_ui.home.visible = false;
    state.editor_ui.agent_settings.mcp_server.running = true;
    let original = Canvas::capture(&state);
    let mut server = McpLiveServer::start(0).unwrap();
    assert!(mcp_activity::open(&mut state, 700., 1));
    mcp_activity::activate(&mut state, Action::Follow, 1);
    paint_activity(&mut state, 600_000);
    assert!(state.editor_ui.mcp_activity.following);
    assert_eq!(original, Canvas::capture(&state));
    assert_eq!(state.editor_ui.mcp_activity.deadline(600_000), None);
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"pageId":"shipping","node_id":"ship","name":"Packed"}),
    );
    paint_activity(&mut state, 600_100);
    assert_eq!(state.ui.active_page_index, 1);
    paint_activity(&mut state, 1_200_000);
    assert!(state.editor_ui.mcp_activity.following);
    assert_eq!(state.editor_ui.mcp_activity.deadline(1_200_000), None);
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"pageId":"orders","node_id":"search","name":"Lookup"}),
    );
    paint_activity(&mut state, 1_200_100);
    assert_eq!(state.ui.active_page_index, 0);
    assert!(state.editor_ui.mcp_activity.following);
    mcp_activity::activate(&mut state, Action::Return, 1_200_200);
    assert_eq!(original, Canvas::capture(&state));
    assert!(!state.editor_ui.mcp_activity.following);
    server.stop();
}

#[test]
fn manual_browsing_and_local_edits_wait_for_the_next_mcp_target() {
    use op_editor_core::mcp_activity::Action;
    use op_editor_ui::widgets::mcp_activity;
    let mut state = orders();
    state.editor_ui.home.visible = false;
    let mut server = McpLiveServer::start(0).unwrap();
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"pageId":"shipping","node_id":"ship","name":"Packed"}),
    );
    paint_activity(&mut state, 100);
    assert_eq!(state.ui.active_page_index, 0);
    mcp_activity::activate(&mut state, Action::Locate, 110);
    paint_activity(&mut state, 115);
    assert_eq!(state.ui.active_page_index, 1);
    assert!(!state.editor_ui.mcp_activity.following);
    mcp_activity::activate(&mut state, Action::Follow, 200);
    paint_activity(&mut state, 210);
    state.viewport.zoom = 2.;
    state.viewport.pan_x = -1200.;
    paint_activity(&mut state, 220);
    assert!(state.editor_ui.mcp_activity.following);
    assert!(state.set_active_page(0));
    assert!(state.set_active_page_background_color(Some("#123456".into())));
    let local = state.viewport;
    paint_activity(&mut state, 10_000);
    assert_eq!(state.ui.active_page_index, 0);
    assert_eq!(state.viewport, local);
    assert!(state.editor_ui.mcp_activity.following);
    state.editor_ui.hint_pointer_down = true;
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"pageId":"orders","node_id":"search","name":"Find"}),
    );
    paint_activity(&mut state, 10_100);
    assert_eq!(state.viewport, local);
    call(
        &mut server,
        &mut state,
        "update_node",
        json!({"pageId":"shipping","node_id":"ship","name":"Sent"}),
    );
    paint_activity(&mut state, 10_200);
    assert_eq!(state.ui.active_page_index, 0);
    state.editor_ui.hint_pointer_down = false;
    state.editor_ui.agent_settings_open = true;
    paint_activity(&mut state, 11_000);
    assert_eq!(state.ui.active_page_index, 0);
    state.editor_ui.agent_settings_open = false;
    paint_activity(&mut state, 11_100);
    assert_eq!(state.ui.active_page_index, 1);
    assert!(state.editor_ui.mcp_activity.following);
    assert_eq!(state.viewport.zoom, 2.);
    mcp_activity::activate(&mut state, Action::Stop, 11_200);
    assert!(!state.editor_ui.mcp_activity.following);
    assert!(state.editor_ui.mcp_activity.original.is_some());
    mcp_activity::activate(&mut state, Action::Return, 11_300);
    assert_eq!(state.ui.active_page_index, 0);
    assert_eq!(state.viewport.zoom, 1.25);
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
    let metadata: serde_json::Value =
        serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
    assert_eq!(metadata["nodeId"], "card");
    assert!(metadata.get("image_base64").is_none());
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
fn implicit_page_write_follows_the_original_page_after_promotion_and_reorder() {
    let mut state = EditorState::new();
    assert!(state.doc.pages.is_none());
    let mut server = McpLiveServer::start(0).unwrap();
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert_eq!(pages["activePageIndex"], 0);

    assert_eq!(state.add_page(), Some(1));
    let second = state.doc.pages.as_ref().unwrap()[1].clone();
    assert!(state.reorder_page(1, 0));
    call(
        &mut server,
        &mut state,
        "insert_node",
        json!({"data":{"type":"rectangle","name":"Review marker","width":100,"height":80}}),
    );
    let pages = state.doc.pages.as_ref().unwrap();
    assert_eq!(pages[0], second);
    assert_eq!(pages[1].children.len(), 1);
    assert_eq!(
        pages[1].children[0].base().name.as_deref(),
        Some("Review marker")
    );
    assert_eq!(state.ui.active_page_index, 0);
    server.stop();
}

#[test]
fn implicit_page_identity_survives_history_and_never_falls_back_after_removal() {
    let mut state = EditorState::new();
    let mut server = McpLiveServer::start(0).unwrap();
    call(&mut server, &mut state, "list_pages", json!({}));
    state.commit_history();
    assert_eq!(state.add_page(), Some(1));
    assert!(state.reorder_page(1, 0));
    assert!(state.undo());
    assert!(state.doc.pages.is_none());
    assert!(state.redo());
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert_eq!(pages["activePageIndex"], 1);

    assert!(state.remove_page(1));
    let remaining = state.doc.pages.as_ref().unwrap()[0].clone();
    let rejected = request(
        &mut server,
        &mut state,
        "insert_node",
        json!({"data":{"type":"rectangle","name":"Wrong page","width":100,"height":80}}),
    );
    assert!(rejected["error"]["message"]
        .as_str()
        .unwrap()
        .contains("set_active_page"));
    assert_eq!(state.doc.pages.as_ref().unwrap()[0], remaining);
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":remaining.id}),
    );
    let agent = call(&mut server, &mut state, "get_selection", json!({}));
    assert_eq!(agent["activePageId"], remaining.id);
    server.stop();
}

fn check_recreated_page(observe_deletion: bool) {
    use op_editor_core::{host_press_transitions::with_doc_history, page_groups::Change};

    let mut state = EditorState::new();
    let mut server = McpLiveServer::start(0).unwrap();
    assert!(state.organize_pages(Change::Add(None)));
    assert!(state.rename_page(1, "Shipping"));
    let old_id = state.doc.pages.as_ref().unwrap()[1].id.clone();
    assert!(state.set_active_page(0));
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":old_id}),
    );
    assert_eq!(
        call(&mut server, &mut state, "list_pages", json!({}))["activePageIndex"],
        1
    );
    assert!(with_doc_history(&mut state, |editor| editor.remove_page(1)));
    if observe_deletion {
        let pages = call(&mut server, &mut state, "list_pages", json!({}));
        assert!(pages["activePageIndex"].is_null());
    }
    assert!(state.organize_pages(Change::Add(None)));
    assert!(state.rename_page(1, "Refunds"));
    let replacement = state.doc.pages.as_ref().unwrap()[1].clone();
    assert_eq!(replacement.id, old_id);
    let insert =
        json!({"data":{"type":"rectangle","name":"Review marker","width":100,"height":80}});
    let response = request(&mut server, &mut state, "insert_node", insert.clone());
    assert_eq!(state.doc.pages.as_ref().unwrap()[1], replacement);
    assert!(response["error"]["message"]
        .as_str()
        .is_some_and(|message| message.contains("set_active_page")));
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert!(pages["activePageIndex"].is_null());
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":replacement.id}),
    );
    call(&mut server, &mut state, "insert_node", insert);
    let current = &state.doc.pages.as_ref().unwrap()[1];
    assert_eq!(current.children.len(), replacement.children.len() + 1);
    server.stop();
}

#[test]
fn deleted_agent_page_needs_explicit_recovery_after_creating_another_page() {
    check_recreated_page(true);
}

#[test]
fn deleted_agent_page_cannot_be_replaced_between_mcp_calls() {
    check_recreated_page(false);
}

#[test]
fn deleting_a_group_invalidates_saved_views_and_targets_even_after_undo() {
    use op_editor_core::{mcp_activity::Canvas, page_groups::Change};
    let mut state = EditorState::new();
    let mut server = McpLiveServer::start(0).unwrap();
    let original = Canvas::capture(&state);
    assert!(state.organize_pages(Change::Add(None)));
    let saved = Canvas::capture(&state);
    call(
        &mut server,
        &mut state,
        "insert_node",
        json!({"data":{"type":"rectangle","width":100,"height":80}}),
    );
    let target = state.editor_ui.mcp_activity.target.clone().unwrap();
    assert!(state.organize_pages(Change::Create("Orders".into(), vec![1])));
    let group = state.group_at_page(1).unwrap().id.clone();
    assert_eq!(target.page_index(&state), Some(1));
    assert!(state.organize_pages(Change::Delete(group)));
    assert!(state.undo());
    assert_eq!(target.page_index(&state), None);
    assert_eq!(saved.index(&state), None);
    assert!(state.redo());
    assert_eq!(state.duplicate_page(0), Some(1));
    assert_eq!(original.index(&state), Some(0));
    assert_eq!(saved.index(&state), None);
    assert_eq!(target.page_index(&state), None);
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert!(pages["activePageIndex"].is_null());
    server.stop();
}

#[test]
fn deleting_the_active_page_through_mcp_does_not_select_its_neighbor() {
    let mut state = orders();
    let mut server = McpLiveServer::start(0).unwrap();
    call(
        &mut server,
        &mut state,
        "set_active_page",
        json!({"pageId":"shipping"}),
    );
    call(&mut server, &mut state, "delete_page", json!({"index":"1"}));
    let pages = call(&mut server, &mut state, "list_pages", json!({}));
    assert!(pages["activePageIndex"].is_null());
    assert_eq!(state.ui.active_page_index, 0);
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
