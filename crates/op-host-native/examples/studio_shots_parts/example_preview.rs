//! Run the production Home press path before capturing the example reader.
use super::{home_host, shoot, HomeDevice, HomeFamily, Locale};
use op_editor_ui::widgets::HomeSurface;

pub(super) fn run(out: &str) {
    for (name, w, h, family, page, dark) in [
        ("coffee", 1440., 900., HomeFamily::KnowledgeCards, 0, false),
        ("inside", 1180., 820., HomeFamily::KnowledgeCards, 1, true),
        (
            "tutorial",
            390.,
            844.,
            HomeFamily::ScreenshotTutorial,
            1,
            false,
        ),
        ("slides", 1024., 720., HomeFamily::Presentation, 2, false),
    ] {
        let mut host = home_host(Locale::ZhCn, family, HomeDevice::Mobile);
        let ui = &mut host.editor_state_mut().editor_ui;
        ui.theme_mode = if dark {
            op_editor_core::ThemeMode::Dark
        } else {
            op_editor_core::ThemeMode::Light
        };
        if w < 600. {
            ui.touch = true;
            ui.size_class = op_editor_core::size_class::EditorSizeClass::Compact;
        }
        if name == "coffee" {
            shoot(&mut host, w, h, out, "home");
        }
        let home = HomeSurface::for_editor(host.editor_state()).unwrap();
        let area = home.layout(w, h).preview_art;
        let point = area.origin + area.size * 0.5;
        host.apply_press(point.x, point.y, w, h);
        host.apply_release_with_viewport(w, h);
        for _ in 0..page {
            assert!(host.apply_home_caret(true, false));
        }
        assert_eq!(
            host.editor_state()
                .editor_ui
                .home
                .preview
                .as_ref()
                .unwrap()
                .page,
            page
        );
        shoot(&mut host, w, h, out, name);
        if name == "coffee" {
            assert!(host.home_preview_key("+", false));
            assert!(host.home_preview_key("+", false));
            host.apply_press(w * 0.5, h * 0.5, w, h);
            host.apply_cursor_move(w * 0.5 + 100., h * 0.5 + 260.);
            host.apply_release_with_viewport(w, h);
            let preview = host.editor_state().editor_ui.home.preview.as_ref().unwrap();
            assert!(preview.pan[1] > 0.);
            shoot(&mut host, w, h, out, "zoom");
        }
    }
}
