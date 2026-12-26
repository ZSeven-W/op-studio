//! Collapsible Pages / Layers section regressions: header hit targets,
//! folded geometry, the folded header paint, the history-free toggle, that
//! a folded section keeps its scroll offset and its pending reveals, that a
//! layer rename unfolds Layers, and that a fold takes the divider's grab
//! band away.

use super::layer_context_flow::apply_layer_context_action;
use super::layer_context_menu::LayerContextAction;
use super::layer_panel::{LayerPanel, LayerPanelHit, LAYER_PANEL_WIDTH};
use super::layer_split_flow;
use super::page_organizer;
use super::press_flow::{apply_layer_panel_click, LayerPanelClick};
use super::scroll_flow::{reveal_layer_panel_selection, scroll_layer_panel};
use super::test_capture_backend::CaptureBackend;
use super::PaintCx;
use super::Widget;
use crate::{Point2D, Rect};
use op_editor_core::editor_ui_state::LayerPanelSection;
use op_editor_core::ui_draft::LayerContextTarget;
use op_editor_core::{EditorState, NodeId};

const HEADER: f32 = 28.0;
const PAGE_ROW: f32 = 32.0;
const LAYER_ROW: f32 = 28.0;
const GAP: f32 = 8.0;

/// `pages` pages named `Page N`, each with three rectangles.
fn paged_state(pages: usize) -> EditorState {
    let page_json = (0..pages)
        .map(|page| {
            let children = (0..3)
                .map(|row| {
                    format!(
                        r#"{{"type":"rectangle","id":"n-{page}-{row}","name":"Layer {row}","width":10,"height":10}}"#
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(r#"{{"id":"p-{page}","name":"Page {page}","children":[{children}]}}"#)
        })
        .collect::<Vec<_>>()
        .join(",");
    let src = format!(r#"{{"version":"1.0.0","children":[],"pages":[{page_json}]}}"#);
    let doc = jian_ops_schema::load_str(&src)
        .expect("section fixture parses")
        .value;
    EditorState::from_document(doc)
}

fn rail(height: f32) -> Rect {
    Rect {
        origin: Point2D::new(0.0, 0.0),
        size: Point2D::new(LAYER_PANEL_WIDTH, height),
    }
}

fn click(state: &mut EditorState, rect: Rect, point: Point2D) -> Option<LayerPanelClick> {
    let hit = LayerPanel::from_editor(state).hit_test(rect, point)?;
    Some(apply_layer_panel_click(state, hit, 0, false))
}

#[test]
fn header_rows_toggle_their_section_and_plus_still_adds_a_page() {
    let state = paged_state(3);
    let panel = LayerPanel::from_editor(&state);
    let rect = rail(600.0);
    let r = panel.regions(rect);
    let pages_header = Point2D::new(60.0, r.pages_header_y + HEADER / 2.0);
    let layers_header = Point2D::new(60.0, r.layers_header_y + HEADER / 2.0);
    assert_eq!(
        panel.hit_test(rect, pages_header),
        Some(LayerPanelHit::ToggleSection(LayerPanelSection::Pages))
    );
    assert_eq!(
        panel.hit_test(rect, layers_header),
        Some(LayerPanelHit::ToggleSection(LayerPanelSection::Layers))
    );
    let plus = Point2D::new(rect.size.x - 18.0, r.pages_header_y + HEADER / 2.0);
    assert_eq!(panel.hit_test(rect, plus), Some(LayerPanelHit::AddPage));
}

#[test]
fn touch_headers_toggle_their_section_too() {
    let mut state = paged_state(3);
    state.editor_ui.touch = true;
    let rect = rail(600.0);
    for section in [LayerPanelSection::Pages, LayerPanelSection::Layers] {
        let panel = LayerPanel::from_editor(&state);
        let r = panel.regions(rect);
        let y = match section {
            LayerPanelSection::Pages => r.pages_header_y,
            LayerPanelSection::Layers => r.layers_header_y,
        };
        let header = Point2D::new(60.0, y + panel.metrics.section_header_height / 2.0);
        click(&mut state, rect, header);
        assert!(state
            .editor_ui
            .layer_sections_collapsed
            .is_collapsed(section));
    }
}

#[test]
fn toggling_a_section_is_view_state_outside_history() {
    let mut state = paged_state(3);
    let rect = rail(600.0);
    let header = Point2D::new(60.0, 8.0 + HEADER / 2.0);
    assert_eq!(
        click(&mut state, rect, header),
        Some(LayerPanelClick::Dirty)
    );
    assert!(state.editor_ui.layer_sections_collapsed.pages);
    assert!(!state.history.can_undo());
    // Folding survives a document replacement — it is a chrome preference.
    state.editor_ui.clear_document_derived();
    assert!(state.editor_ui.layer_sections_collapsed.pages);
    assert_eq!(
        click(&mut state, rect, header),
        Some(LayerPanelClick::Dirty)
    );
    assert!(!state.editor_ui.layer_sections_collapsed.pages);
}

#[test]
fn folded_pages_lift_layers_under_its_header() {
    let mut state = paged_state(3);
    state.editor_ui.layer_sections_collapsed.pages = true;
    let panel = LayerPanel::from_editor(&state);
    let rect = rail(600.0);
    let r = panel.regions(rect);
    assert_eq!(r.pages_view_h, 0.0);
    assert_eq!(r.layers_header_y, 8.0 + HEADER + GAP);
    // Where page 0 used to sit is now the Layers header…
    let old_page_row = Point2D::new(60.0, 8.0 + HEADER + PAGE_ROW / 2.0);
    assert_eq!(
        panel.hit_test(rect, old_page_row),
        Some(LayerPanelHit::ToggleSection(LayerPanelSection::Layers))
    );
    // …and the first layer row follows it directly.
    let first_layer = Point2D::new(60.0, r.layers_rows_top + LAYER_ROW / 2.0);
    assert_eq!(
        panel.hit_test(rect, first_layer),
        Some(LayerPanelHit::Layer(panel.items[0].node_id.clone()))
    );
}

#[test]
fn folded_layers_sit_at_the_bottom_under_the_page_list() {
    let rect = rail(600.0);
    let expanded = LayerPanel::from_editor(&paged_state(12)).regions(rect);
    // Open, the divider's default applies: the 384 px page list is capped
    // at half of the 520 px rows share.
    assert_eq!(
        expanded.pages_view_h, 260.0,
        "half the rows share when open"
    );

    let bottom_header_y = 600.0 - 8.0 - HEADER;
    let rows_room = 600.0 - (8.0 + HEADER + GAP + HEADER + 8.0);
    for pages in [1, 12] {
        let mut state = paged_state(pages);
        state.editor_ui.layer_sections_collapsed.layers = true;
        let panel = LayerPanel::from_editor(&state);
        let r = panel.regions(rect);
        assert_eq!(
            r.layers_header_y, bottom_header_y,
            "{pages} page(s): folded Layers header at the bottom"
        );
        assert_eq!(
            r.pages_view_h, rows_room,
            "{pages} page(s): pages fill the rail"
        );
        assert_eq!(r.layers_view_h, 0.0);
        assert_eq!(
            r.pages.max_offset, 0.0,
            "{pages} page(s) fit, nothing scrolls"
        );
        let last_page = Point2D::new(60.0, r.pages_rows_top + (pages as f32 - 0.5) * PAGE_ROW);
        assert_eq!(
            panel.hit_test(rect, last_page),
            Some(LayerPanelHit::Page(pages - 1))
        );
        // The blank room under a short list hits nothing.
        let blank = Point2D::new(60.0, r.pages_rows_top + pages as f32 * PAGE_ROW + 4.0);
        assert_eq!(panel.hit_test(rect, blank), None);
        let header = Point2D::new(60.0, r.layers_header_y + HEADER / 2.0);
        assert_eq!(
            panel.hit_test(rect, header),
            Some(LayerPanelHit::ToggleSection(LayerPanelSection::Layers))
        );
    }

    // A short rail scrolls the page list that no longer fits.
    let mut state = paged_state(12);
    state.editor_ui.layer_sections_collapsed.layers = true;
    let r = LayerPanel::from_editor(&state).regions(rail(300.0));
    assert_eq!(r.pages_view_h, 300.0 - (8.0 + HEADER + GAP + HEADER + 8.0));
    assert_eq!(r.layers_header_y, 300.0 - 8.0 - HEADER);
    assert!(r.pages.max_offset > 0.0, "the rest scrolls");
}

#[test]
fn a_folded_section_takes_the_divider_away() {
    let rect = rail(600.0);
    for (pages, layers) in [(true, false), (false, true), (true, true)] {
        let mut state = paged_state(3);
        state.editor_ui.layer_sections_collapsed.pages = pages;
        state.editor_ui.layer_sections_collapsed.layers = layers;
        let panel = LayerPanel::from_editor(&state);
        let r = panel.regions(rect);
        assert!(panel.split_handle_rect(rect, &r).is_none());
        let line = Point2D::new(60.0, r.layers_header_y - GAP / 2.0);
        for now_ms in [0, 100] {
            assert!(!layer_split_flow::press(
                &mut state, &panel, rect, line, now_ms
            ));
        }
        assert_eq!(state.editor_ui.layer_split.pages_height, None);
        assert!(state.editor_ui.layer_split.drag.is_none());
    }
}

#[test]
fn both_folded_stack_their_headers_at_the_top() {
    let mut state = paged_state(3);
    state.editor_ui.layer_sections_collapsed.pages = true;
    state.editor_ui.layer_sections_collapsed.layers = true;
    let r = LayerPanel::from_editor(&state).regions(rail(600.0));
    assert_eq!(r.pages_header_y, 8.0);
    assert_eq!(r.layers_header_y, 8.0 + HEADER + GAP);
    assert_eq!((r.pages_view_h, r.layers_view_h), (0.0, 0.0));
}

#[test]
fn folded_pages_header_shows_only_its_label() {
    let mut state = paged_state(3);
    let _ = state.set_active_page(2);
    state.editor_ui.layer_sections_collapsed.pages = true;
    let panel = LayerPanel::from_editor(&state);
    let rect = rail(600.0);
    let mut backend = CaptureBackend::default();
    panel.paint(
        &mut PaintCx {
            backend: &mut backend,
        },
        rect,
    );
    let header: Vec<_> = backend
        .texts
        .iter()
        .filter(|(_, p)| p.y < 8.0 + HEADER)
        .map(|(t, _)| t.as_str())
        .collect();
    assert_eq!(header, vec![panel.pages_label]);
    // Folded: no page row labels are painted at all.
    assert!(!backend.texts.iter().any(|(t, _)| t.starts_with("Page ")));
}

#[test]
fn wheel_over_a_folded_section_leaves_its_hidden_rows_alone() {
    let mut state = paged_state(12);
    let rect = rail(600.0);
    let header = Point2D::new(60.0, 8.0 + HEADER / 2.0);

    // Sanity: the open page list (12 rows, 6 visible) scrolls.
    let panel = LayerPanel::from_editor(&state);
    assert_eq!(
        scroll_layer_panel(&mut state, &panel, rect, header, 0.0, -40.0),
        Some(true)
    );
    let open_offset = state.editor_ui.layer_pages_scroll.offset;
    assert!(open_offset > 0.0);

    // Folded Pages: the wheel over its header keeps the stored offset.
    state.editor_ui.layer_sections_collapsed.pages = true;
    let panel = LayerPanel::from_editor(&state);
    assert_eq!(panel.regions(rect).pages.max_offset, 0.0);
    assert_eq!(
        scroll_layer_panel(&mut state, &panel, rect, header, 0.0, -40.0),
        Some(false)
    );
    assert_eq!(state.editor_ui.layer_pages_scroll.offset, open_offset);

    // Folded Layers: so does the wheel below its header.
    state.editor_ui.layer_sections_collapsed = Default::default();
    state.editor_ui.layer_sections_collapsed.layers = true;
    state.editor_ui.layer_layers_scroll.offset = 20.0;
    let panel = LayerPanel::from_editor(&state);
    let r = panel.regions(rect);
    assert_eq!(r.layers.max_offset, 0.0);
    let below = Point2D::new(60.0, r.layers_rows_top + 4.0);
    assert_eq!(
        scroll_layer_panel(&mut state, &panel, rect, below, 0.0, -40.0),
        Some(false)
    );
    assert_eq!(state.editor_ui.layer_layers_scroll.offset, 20.0);
}

#[test]
fn page_reveal_waits_until_pages_unfold() {
    let mut state = paged_state(12);
    let rect = rail(600.0);
    state.editor_ui.layer_pages_scroll.offset = 40.0;
    state.editor_ui.layer_sections_collapsed.pages = true;
    assert!(state.set_active_page(11));

    // Folded: the target stays pending and the stored offset stays put.
    let panel = LayerPanel::from_editor(&state);
    page_organizer::reveal(&mut state, &panel, rect);
    assert!(state.page_nav.reveal.is_some());
    assert_eq!(state.editor_ui.layer_pages_scroll.offset, 40.0);

    state.editor_ui.layer_sections_collapsed.pages = false;
    let panel = LayerPanel::from_editor(&state);
    page_organizer::reveal(&mut state, &panel, rect);
    assert!(state.page_nav.reveal.is_none());
    let max_offset = panel.regions(rect).pages.max_offset;
    assert_eq!(state.editor_ui.layer_pages_scroll.offset, max_offset);
}

#[test]
fn renaming_a_layer_from_the_context_menu_unfolds_layers() {
    let mut state = paged_state(1);
    state.editor_ui.layer_sections_collapsed.layers = true;
    let target = LayerContextTarget::Layer(NodeId::new("n-0-1".to_string()));
    apply_layer_context_action(
        &mut state,
        &mut 1,
        LayerContextAction::RenameLayer,
        target,
        0,
    );
    assert!(state.ui.layer_rename.is_some());
    assert!(!state.editor_ui.layer_sections_collapsed.layers);
}

#[test]
fn selection_reveal_waits_until_layers_unfold() {
    let src = r#"{"version":"1.0.0","children":[
        {"type":"frame","id":"f","name":"Frame","width":100,"height":100,"children":[
            {"type":"rectangle","id":"r","name":"Inner","width":10,"height":10}
        ]}
    ]}"#;
    let doc = jian_ops_schema::load_str(src)
        .expect("reveal fixture parses")
        .value;
    let mut state = EditorState::from_document(doc);
    let rect = rail(600.0);
    let frame = NodeId::new("f".to_string());
    let inner = NodeId::new("r".to_string());
    state.toggle_node_collapsed(&frame);
    state.set_single_selection(inner.clone());
    state.editor_ui.layer_sections_collapsed.layers = true;

    // Folded: no tree walk, no ancestor expansion, anchor stays pending
    // so the host retries once the section opens.
    let panel = LayerPanel::from_editor(&state);
    assert!(!reveal_layer_panel_selection(&mut state, &panel, rect));
    assert!(state.editor_ui.collapsed_layers.contains(&frame));
    assert_eq!(state.editor_ui.last_revealed_layer_anchor, None);

    state.editor_ui.layer_sections_collapsed.layers = false;
    let panel = LayerPanel::from_editor(&state);
    let _ = reveal_layer_panel_selection(&mut state, &panel, rect);
    assert!(!state.editor_ui.collapsed_layers.contains(&frame));
    assert_eq!(state.editor_ui.last_revealed_layer_anchor, Some(inner));
}
