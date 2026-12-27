//! App-level preferences survive whole-state replacement (New / Open /
//! templates).

use super::*;
use op_editor_core::PencilCursorStyle;

#[test]
fn app_preferences_preserve_the_pencil_cursor_and_agent_swarm() {
    let mut previous = EditorState::new();
    previous.editor_ui.pencil_cursor_style = PencilCursorStyle::Crayon;
    previous.editor_ui.agent_swarm_enabled = true;
    let mut next = EditorState::starter();

    preserve_app_preferences(&previous, &mut next);

    assert_eq!(
        next.editor_ui.pencil_cursor_style,
        PencilCursorStyle::Crayon
    );
    assert!(next.editor_ui.agent_swarm_enabled);
}

#[test]
fn app_preferences_preserve_prompt_center_store_state() {
    let mut previous = EditorState::new();
    previous
        .editor_ui
        .prompt_center
        .install_custom_prompts(Vec::new(), true);
    previous.editor_ui.prompt_center.add_custom_prompt(
        "Reusable".into(),
        "Reusable body".into(),
        op_editor_core::prompt_center_catalog::PromptCategory::Modify,
        42,
    );
    let mut next = EditorState::new();

    preserve_app_preferences(&previous, &mut next);

    assert_eq!(next.editor_ui.prompt_center.custom_prompts.len(), 1);
    assert!(next.editor_ui.prompt_center.custom_store_writable);
    assert!(next.editor_ui.prompt_center.custom_store_dirty);
}
