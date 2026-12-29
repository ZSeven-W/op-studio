use super::*;
use op_editor_core::{AppPages, HomeDevice, HomeFamily, SlideRatio};

fn center(r: Rect) -> Point2D {
    r.origin + r.size * 0.5
}

#[test]
fn example_viewer_uses_authored_boards_and_respects_task_options() {
    let mut home = HomeState::default();
    for (family, expected) in [
        (HomeFamily::KnowledgeCards, 5),
        (HomeFamily::ScreenshotTutorial, 3),
        (HomeFamily::EventPoster, 2),
        (HomeFamily::Presentation, 5),
        (HomeFamily::Web, 1),
        (HomeFamily::Infographic, 1),
    ] {
        home.set_task(family, 100);
        open(&mut home, HomeHit::Preview(Action::Open));
        let view = home.preview.as_ref().unwrap();
        assert_eq!(count(view), expected, "{}", view.template);
        for _ in 0..8 {
            step(&mut home, true);
        }
        assert_eq!(home.preview.as_ref().unwrap().page, expected - 1);
        assert!(home.close_preview());
    }
    home.set_task(HomeFamily::AppUi, 200);
    home.set_device(HomeDevice::Mobile);
    home.set_app_pages(AppPages::Single);
    open(&mut home, HomeHit::Preview(Action::Open));
    assert_eq!(count(home.preview.as_ref().unwrap()), 1);
    home.close_preview();
    home.set_app_pages(AppPages::Multiple);
    open(&mut home, HomeHit::Preview(Action::Open));
    assert_eq!(count(home.preview.as_ref().unwrap()), 3);
    home.close_preview();
    home.set_task(HomeFamily::Presentation, 300);
    home.set_ratio(SlideRatio::Classic43);
    open(&mut home, HomeHit::Preview(Action::Open));
    let view = home.preview.as_ref().unwrap();
    assert_eq!(view.template, "openpencil-intro-deck-43");
    assert_eq!(count(view), 5);
    home.hide();
    assert!(home.preview.is_none());
}

#[test]
fn example_viewer_hit_targets_stay_inside_the_modal_on_phone_and_desktop() {
    let mut home = HomeState::default();
    open(&mut home, HomeHit::ExploreCard(HomeFamily::KnowledgeCards));
    for (w, h) in [
        (320., 568.),
        (390., 844.),
        (844., 390.),
        (1180., 720.),
        (1920., 1080.),
    ] {
        let viewport = Rect::xywh(0., 0., w, h);
        let view = home.preview.as_ref().unwrap();
        let layout = Layout::new(view, viewport);
        for (hit_id, r) in focus_targets(view, viewport) {
            assert_eq!(hit(view, viewport, center(r)), hit_id);
            assert!(layout.panel.contains(r.origin));
            assert!(layout.panel.contains(r.origin + r.size));
        }
        assert_eq!(
            hit(view, viewport, Point2D::ZERO),
            HomeHit::Preview(Action::Close)
        );
        assert_eq!(
            hit(view, viewport, center(layout.stage)),
            HomeHit::Preview(Action::Stage)
        );
    }
}

#[test]
fn example_viewer_zoom_and_drag_are_bounded_and_fit_resets_both() {
    let mut home = HomeState::default();
    open(&mut home, HomeHit::ExploreCard(HomeFamily::KnowledgeCards));
    let viewport = Rect::xywh(0., 0., 1000., 800.);
    let cursor = center(viewport);
    for _ in 0..20 {
        assert!(wheel(&mut home, viewport, cursor, 100.));
    }
    home.pressed = Some(HomeHit::Preview(Action::Stage));
    home.preview.as_mut().unwrap().drag_from = Some(cursor.to_array());
    assert!(drag(&mut home, viewport, Point2D::splat(50000.)));
    let view = home.preview.as_ref().unwrap();
    assert_eq!(view.zoom, 8.);
    assert!(view.pan.iter().all(|v| *v > 0. && *v < 5000.));
    control(&mut home, Action::Fit);
    let view = home.preview.as_ref().unwrap();
    assert_eq!(view.zoom, 1.);
    assert_eq!(view.pan, [0.; 2]);
}
