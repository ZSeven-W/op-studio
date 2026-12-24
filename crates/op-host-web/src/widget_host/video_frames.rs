//! The widget side of `web_video`: where decoded pictures are handed to the
//! canvas and the timeline. `web_video` itself only deals with the browser's
//! `<video>` elements, so everything it needs from the widgets is named here.

pub(crate) use op_editor_ui::widgets::host_canvas_geometry::motion_timeline_shown;
pub(crate) use op_editor_ui::widgets::video_frames::{
    place_of, set_canvas_pictures, set_film_strips, FilmStrip,
};
