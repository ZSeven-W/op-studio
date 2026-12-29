use super::WidgetHostNative;
use op_editor_core::{agent_settings::AgentSettingsTab, mcp_activity::Action};
use op_editor_ui::{
    widgets::{mcp_activity, TopBar, TopBarHit, TOP_BAR_HEIGHT},
    Point2D, Rect,
};

#[test]
fn browsing_keeps_following_and_explicit_stop_allows_resume() {
    let mut host = WidgetHostNative::new();
    host.editor_state_mut().viewport.zoom = 0.5;
    let ui = &mut host.editor_state_mut().editor_ui;
    ui.home.visible = false;
    ui.external_cli_available = true;
    ui.agent_settings.mcp_server.running = true;
    open_and_choose(&mut host, Action::Follow);
    host.apply_press(600., 400., WIDTH, HEIGHT);
    host.apply_release_with_viewport(WIDTH, HEIGHT);
    mcp_activity::prepare(host.editor_state_mut(), 95_000, false);
    assert!(!host.editor_state().selection.is_empty());
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    host.apply_press(600., 620., WIDTH, HEIGHT);
    host.apply_release_with_viewport(WIDTH, HEIGHT);
    mcp_activity::prepare(host.editor_state_mut(), 100_000, false);
    assert!(host.editor_state().selection.is_empty());
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    assert!(host.apply_pinch_gesture(600., 400., 60., WIDTH, HEIGHT));
    mcp_activity::prepare(host.editor_state_mut(), 100_010, false);
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    let before = host.editor_state().viewport;
    host.apply_pan_press(650., 500.);
    host.apply_cursor_move(720., 490.);
    host.apply_release_with_viewport(WIDTH, HEIGHT);
    mcp_activity::prepare(host.editor_state_mut(), 100_300, false);
    assert_ne!(before, host.editor_state().viewport);
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    assert!(host.apply_escape());
    let activity = &host.editor_state().editor_ui.mcp_activity;
    assert!(!activity.following);
    assert!(activity.stopped);
    let resume = (0..WIDTH as usize)
        .map(|left| Point2D::new(left as f32, 74.))
        .find(|point| {
            mcp_activity::hit(host.editor_state(), *point, WIDTH, HEIGHT) == Some(Action::Follow)
        })
        .unwrap();
    click(&mut host, resume);
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    assert!(!host.editor_state().editor_ui.mcp_activity.stopped);
}

const WIDTH: f32 = 1280.;
const HEIGHT: f32 = 800.;

fn click(host: &mut WidgetHostNative, point: Point2D) {
    host.apply_cursor_move(point.x, point.y);
    assert!(host.apply_press(point.x, point.y, WIDTH, HEIGHT));
    host.apply_release_with_viewport(WIDTH, HEIGHT);
}

fn open_and_choose(host: &mut WidgetHostNative, action: Action) {
    let mut bar = TopBar::for_editor_ui(&host.editor_state().editor_ui);
    bar.chip_text_w = Some(host.topbar_chip_text_w(&bar));
    let bounds = Rect::xywh(0., 0., WIDTH, TOP_BAR_HEIGHT);
    let chip = (0..WIDTH as usize)
        .map(|left| Point2D::new(left as f32, TOP_BAR_HEIGHT / 2.))
        .find(|point| {
            host.topbar_hit_test(&bar, bounds, *point) == Some(TopBarHit::OpenAgentSettings)
        })
        .unwrap();
    click(host, chip);
    let anchor = host.editor_state().editor_ui.mcp_activity.menu.unwrap();
    let button = (48..300)
        .step_by(4)
        .map(|top| Point2D::new(anchor, top as f32))
        .find(|point| mcp_activity::hit(host.editor_state(), *point, WIDTH, HEIGHT) == Some(action))
        .unwrap();
    click(host, button);
    assert!(host.editor_state().editor_ui.mcp_activity.menu.is_none());
}

#[test]
fn mcp_chip_can_follow_before_an_edit_and_still_opens_both_settings_tabs() {
    let mut host = WidgetHostNative::new();
    let ui = &mut host.editor_state_mut().editor_ui;
    ui.home.visible = false;
    ui.external_cli_available = true;
    ui.agent_settings.mcp_server.running = true;
    open_and_choose(&mut host, Action::Follow);
    assert!(host.editor_state().editor_ui.mcp_activity.following);
    assert!(host.apply_escape());
    assert!(!host.editor_state().editor_ui.mcp_activity.following);
    for (action, tab) in [
        (Action::Settings, AgentSettingsTab::Mcp),
        (Action::Agents, AgentSettingsTab::Agents),
    ] {
        open_and_choose(&mut host, action);
        assert!(host.editor_state().editor_ui.agent_settings_open);
        assert_eq!(host.editor_state().editor_ui.agent_settings.tab, tab);
        host.editor_state_mut().editor_ui.agent_settings_open = false;
    }
}
