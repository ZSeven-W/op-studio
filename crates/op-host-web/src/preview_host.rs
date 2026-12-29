//! Preview session construction over the pure-Rust `JianTextMeasure` backend.
//!
//! Both the `WgpuWebBackend` design canvas and Preview hit-test layout share
//! `jian-text` (`skrifa` + `parley`), keeping preview geometry aligned with
//! painted glyphs without any CanvasKit or JS text-measurement bridge.

use std::rc::Rc;

use op_pen_loader::JianTextMeasure;
use op_preview_core::PreviewSession;

/// Build a preview session backed by pure-Rust [`JianTextMeasure`].
pub fn enter_preview(
    state: &op_editor_core::EditorState,
    canvas_size: (f32, f32),
    presenting: bool,
    now_ms: u64,
) -> Result<PreviewSession, op_preview_core::PreviewEnterError> {
    let measure_backend = Rc::new(JianTextMeasure::new());

    PreviewSession::enter_from_editor(
        state,
        canvas_size,
        false,
        presenting,
        measure_backend,
        host_motion_preference(),
        now_ms,
    )
}

fn host_motion_preference() -> jian_ops_schema::motion::MotionPreference {
    #[cfg(target_arch = "wasm32")]
    {
        let reduced = web_sys::window()
            .and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok())
            .flatten()
            .is_some_and(|query| query.matches());
        if reduced {
            return jian_ops_schema::motion::MotionPreference::Reduced;
        }
    }
    jian_ops_schema::motion::MotionPreference::Full
}
