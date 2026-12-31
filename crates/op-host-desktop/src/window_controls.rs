//! Which window controls this desktop draws, so the ones the borderless
//! Windows / Linux window paints look and sit like every other app's.

use op_editor_core::{WindowControlStyle, WindowControls};

#[cfg(target_os = "windows")]
pub fn detect() -> WindowControls {
    WindowControls::trailing(WindowControlStyle::Caption)
}

/// GNOME lets the user (and the distribution) pick the buttons and their
/// side; other desktops get the usual three at the right edge.
#[cfg(target_os = "linux")]
pub fn detect() -> WindowControls {
    let is_gnome = std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktops| desktops.split(':').any(|name| name == "GNOME"));
    is_gnome
        .then(gnome_button_layout)
        .flatten()
        .map(|layout| parse_button_layout(&layout))
        .unwrap_or_else(|| WindowControls::trailing(WindowControlStyle::Gnome))
}

#[cfg(target_os = "linux")]
fn gnome_button_layout() -> Option<String> {
    let output = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.wm.preferences", "button-layout"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Parse `'appmenu:minimize,maximize,close'` — left side, colon, right side.
/// Entries that are not window controls (`appmenu`, `icon`, `spacer`) drop out.
#[cfg(any(target_os = "linux", test))]
fn parse_button_layout(layout: &str) -> WindowControls {
    use op_editor_core::WindowControlRequest::{Close, Minimize, Zoom};
    let side = |names: &str| {
        names
            .split(',')
            .filter_map(|name| match name.trim() {
                "close" => Some(Close),
                "minimize" => Some(Minimize),
                "maximize" => Some(Zoom),
                _ => None,
            })
            .collect()
    };
    let layout = layout.trim().trim_matches('\'');
    let (left, right) = layout.split_once(':').unwrap_or((layout, ""));
    WindowControls {
        style: WindowControlStyle::Gnome,
        left: side(left),
        right: side(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_editor_core::WindowControlRequest::{Close, Minimize, Zoom};

    #[test]
    fn button_layout_keeps_the_desktops_sides_and_order() {
        let right = parse_button_layout("'appmenu:minimize,maximize,close'\n");
        assert_eq!(right, WindowControls::trailing(WindowControlStyle::Gnome));

        let left = parse_button_layout("'close,minimize,maximize:'\n");
        assert_eq!(left.left, [Close, Minimize, Zoom]);
        assert!(left.right.is_empty());
    }

    #[test]
    fn button_layout_drops_the_buttons_the_desktop_hides() {
        let stock_gnome = parse_button_layout("'appmenu:close'");
        assert!(stock_gnome.left.is_empty());
        assert_eq!(stock_gnome.right, [Close]);
    }
}
