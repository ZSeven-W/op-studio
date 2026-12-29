//! Transient navigation for the read-only Home example viewer.
use super::{AppPages, HomeDevice, HomeFamily, HomeHit, HomeState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Open,
    Close,
    Previous,
    Next,
    ZoomOut,
    ZoomIn,
    Fit,
    Use,
    Retry,
    Stage,
    Background,
}

#[derive(Debug, Clone)]
pub struct ExamplePreview {
    pub family: HomeFamily,
    pub template: &'static str,
    pub single: bool,
    pub page: usize,
    /// Relative to fitting this board inside the stage.
    pub zoom: f32,
    pub pan: [f32; 2],
    pub drag_from: Option<[f32; 2]>,
    pub opener: HomeHit,
}

impl ExamplePreview {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = [0.; 2];
        self.drag_from = None;
    }

    pub fn step(&mut self, forward: bool, count: usize) {
        let next = if forward {
            self.page.saturating_add(1).min(count.saturating_sub(1))
        } else {
            self.page.saturating_sub(1)
        };
        if next != self.page {
            self.page = next;
            self.fit();
        }
    }

    pub fn zoom_by(&mut self, factor: f32, anchor: [f32; 2]) {
        let next = (self.zoom * factor).clamp(1., 8.);
        if next == 1. {
            self.fit();
            return;
        }
        for (pan, pivot) in self.pan.iter_mut().zip(anchor) {
            *pan = pivot + (*pan - pivot) * next / self.zoom;
        }
        self.zoom = next;
    }
}

impl HomeState {
    pub fn preview_example(&mut self, opener: HomeHit) {
        let family = match opener {
            HomeHit::ExploreCard(family) => family,
            HomeHit::Preview(Action::Open) => self.task,
            _ => return,
        };
        let draft = self.draft_for(family);
        // The desktop multi-screen option shows the console example even
        // though a full multi-screen draft requires a generation turn.
        let template = super::super::home_example_draft::example_draft_template(family, draft)
            .or_else(|| {
                (family == HomeFamily::AppUi && draft.device == HomeDevice::Desktop)
                    .then_some("coffee-counter-desktop")
            });
        let Some(template) = template else { return };
        self.preview = Some(ExamplePreview {
            family,
            template,
            single: family == HomeFamily::AppUi && draft.app_pages == AppPages::Single,
            page: 0,
            zoom: 1.,
            pan: [0.; 2],
            drag_from: None,
            opener,
        });
        self.composer_focused = false;
        self.more_open = false;
        self.hover = None;
        self.key_focus = None;
    }

    pub fn close_preview(&mut self) -> bool {
        let Some(view) = self.preview.take() else {
            return false;
        };
        self.hover = None;
        self.pressed = None;
        self.key_focus = self.key_focus.map(|_| view.opener);
        true
    }
}
