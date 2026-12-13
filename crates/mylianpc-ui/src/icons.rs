//! The application's own symbolic icons.
//!
//! Icon themes disagree about names (Breeze has no fan, Adwaita no
//! speedometer) and draw the same idea in very different styles, so the
//! navigation and status icons ship with the window. They are 16 px,
//! fill-only symbolic SVGs: GTK recolours them with the current text colour,
//! so they follow light and dark themes like any other symbolic icon.

use gtk4 as gtk;

const ICONS: &[(&str, &str)] = &[
    (
        "mylianpc-dashboard-symbolic",
        r#"<path d="M1 1h6v8H1zm8 0h6v5H9zM9 8h6v7H9zM1 11h6v4H1z"/>"#,
    ),
    (
        "mylianpc-lighting-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a5 5 0 0 0-3 9v1.5h6V10a5 5 0 0 0-3-9zm0 1.6a3.4 3.4 0 0 1 2 6.15l-.6.45v.7H6.6v-.7L6 8.75A3.4 3.4 0 0 1 8 2.6z"/><path d="M5.5 12.5h5V14h-5zM6.75 14.5h2.5V15h-2.5z"/>"#,
    ),
    (
        "mylianpc-lcd-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm0 1.6a5.4 5.4 0 1 1 0 10.8A5.4 5.4 0 0 1 8 2.6z"/><path d="M5 6.25h6v1.5H5zm1 2.5h4v1.5H6z"/>"#,
    ),
    (
        "mylianpc-profiles-symbolic",
        r#"<path d="M8 1l7 3.5L8 8 1 4.5z"/><path d="M1 7.4l7 3.5 7-3.5v1.7l-7 3.5-7-3.5z"/><path d="M1 10.6l7 3.5 7-3.5v1.7L8 15.8l-7-3.5z"/>"#,
    ),
    (
        "mylianpc-cooling-symbolic",
        r#"<path d="M7.2 7.2C5.6 5.4 5.4 2.6 7 1.4c1.7-1.2 3.9.4 3.3 2.6-.4 1.6-1.4 2.6-3.1 3.2z"/><path transform="rotate(90 8 8)" d="M7.2 7.2C5.6 5.4 5.4 2.6 7 1.4c1.7-1.2 3.9.4 3.3 2.6-.4 1.6-1.4 2.6-3.1 3.2z"/><path transform="rotate(180 8 8)" d="M7.2 7.2C5.6 5.4 5.4 2.6 7 1.4c1.7-1.2 3.9.4 3.3 2.6-.4 1.6-1.4 2.6-3.1 3.2z"/><path transform="rotate(270 8 8)" d="M7.2 7.2C5.6 5.4 5.4 2.6 7 1.4c1.7-1.2 3.9.4 3.3 2.6-.4 1.6-1.4 2.6-3.1 3.2z"/><circle cx="8" cy="8" r="1.6"/>"#,
    ),
    (
        "mylianpc-devices-symbolic",
        r#"<path fill-rule="evenodd" d="M3.5 3.5h9v9h-9zM5 5v6h6V5z"/><path d="M6.5 6.5h3v3h-3zM5.25 1h1.5v2h-1.5zm4 0h1.5v2h-1.5zm-4 12h1.5v2h-1.5zm4 0h1.5v2h-1.5zM1 5.25h2v1.5H1zm0 4h2v1.5H1zm12-4h2v1.5h-2zm0 4h2v1.5h-2z"/>"#,
    ),
    (
        "mylianpc-settings-symbolic",
        r#"<path d="M1 3.25h14v1.5H1zm0 4h14v1.5H1zm0 4h14v1.5H1z"/><path d="M3.5 1.5h2.5v4.5H3.5zm6 4h2.5V10H9.5zm-4 4H8V14H5.5z"/>"#,
    ),
    (
        "mylianpc-about-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm0 1.6a5.4 5.4 0 1 1 0 10.8A5.4 5.4 0 0 1 8 2.6z"/><path d="M7.2 7h1.6v4.5H7.2z"/><circle cx="8" cy="5" r="1"/>"#,
    ),
    (
        "mylianpc-gpu-symbolic",
        r#"<path fill-rule="evenodd" d="M1 3.5h14v9H1zm1.5 1.5v6h11V5z"/><path fill-rule="evenodd" d="M6 5.75a2.25 2.25 0 1 0 0 4.5 2.25 2.25 0 0 0 0-4.5zm0 1.3a.95.95 0 1 1 0 1.9.95.95 0 0 1 0-1.9z"/><path d="M10 6.5h2.5V8H10zm0 2h2.5v1.5H10zM2.5 12.5H4V15H2.5z"/>"#,
    ),
    (
        "mylianpc-memory-symbolic",
        r#"<path fill-rule="evenodd" d="M1 3h14v7.5H1zm1.5 1.5v4.5h3V4.5zm4.25 0v4.5h2.5V4.5zm3.75 0v4.5h3V4.5z"/><path d="M2 11.5h1.5V14H2zm3 0h1.5V14H5zm3 0h1.5V14H8zm3 0h1.5V14H11z"/>"#,
    ),
    (
        "mylianpc-storage-symbolic",
        r#"<path fill-rule="evenodd" d="M1 4.5h14v7H1zM2.5 6v4h11V6z"/><circle cx="11.5" cy="8" r="1"/><path d="M4 7.25h4v1.5H4z"/>"#,
    ),
    (
        "mylianpc-network-symbolic",
        r#"<path d="M4.25 1 7.5 4.25 6.45 5.3 5 3.85V12H3.5V3.85L2.05 5.3 1 4.25z"/><path d="M11.75 15 8.5 11.75l1.05-1.05L11 12.15V4h1.5v8.15l1.45-1.45L15 11.75z"/>"#,
    ),
    (
        "mylianpc-edit-symbolic",
        r#"<path d="M11.3 1.3l3.4 3.4-9.2 9.2-4 .6.6-4z"/>"#,
    ),
    (
        "mylianpc-delete-symbolic",
        r#"<path d="M5.5 1h5v1.5H15V4H1V2.5h4.5z"/><path fill-rule="evenodd" d="M2.5 5h11l-1 10h-9zM6 7v6h1.5V7zm2.5 0v6H10V7z"/>"#,
    ),
    (
        "mylianpc-ok-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm3.2 4.2 1.1 1.1-5.1 5.1-3-3 1.1-1.1 1.9 1.9z"/>"#,
    ),
    (
        "mylianpc-warning-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1.2 15.2 14H.8zM7.25 6v4h1.5V6zm0 5v1.5h1.5V11z"/>"#,
    ),
    (
        "mylianpc-error-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zM7.25 4v5h1.5V4zm0 6v1.6h1.5V10z"/>"#,
    ),
    (
        "mylianpc-info-symbolic",
        r#"<path fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zM7.25 7v5h1.5V7zm0-3v1.6h1.5V4z"/>"#,
    ),
    (
        "mylianpc-more-symbolic",
        r#"<circle cx="3" cy="8" r="1.5"/><circle cx="8" cy="8" r="1.5"/><circle cx="13" cy="8" r="1.5"/>"#,
    ),
    (
        "mylianpc-refresh-symbolic",
        r#"<path d="M8 2a6 6 0 0 1 5.2 3H11v1.5h4.5V2H14v1.6A7.5 7.5 0 0 0 .6 7.2l1.5.2A6 6 0 0 1 8 2zm5.9 6.6A6 6 0 0 1 2.8 11H5V9.5H.5V14H2v-1.6a7.5 7.5 0 0 0 13.4-3.6z"/>"#,
    ),
    (
        "mylianpc-power-symbolic",
        r#"<path d="M7.25 1h1.5v7h-1.5z"/><path d="M4.4 3.2l1 1.15a4.75 4.75 0 1 0 5.2 0l1-1.15a6.25 6.25 0 1 1-7.2 0z"/>"#,
    ),
    (
        "mylianpc-add-symbolic",
        r#"<path d="M7.25 2h1.5v5.25H14v1.5H8.75V14h-1.5V8.75H2v-1.5h5.25z"/>"#,
    ),
    (
        "mylianpc-remove-symbolic",
        r#"<path d="M2 7.25h12v1.5H2z"/>"#,
    ),
    (
        "mylianpc-import-symbolic",
        r#"<path d="M7.25 1h1.5v7.2l2.45-2.45 1.05 1.05L8 11.05 3.75 6.8 4.8 5.75l2.45 2.45z"/><path d="M1 10h1.5v3.5h11V10H15v5H1z"/>"#,
    ),
    (
        "mylianpc-export-symbolic",
        r#"<path d="M7.25 11V3.8L4.8 6.25 3.75 5.2 8 .95l4.25 4.25-1.05 1.05-2.45-2.45V11z"/><path d="M1 10h1.5v3.5h11V10H15v5H1z"/>"#,
    ),
    (
        "mylianpc-copy-symbolic",
        r#"<path fill-rule="evenodd" d="M5 1h10v10H5zm1.5 1.5v7h7v-7z"/><path d="M1 5h2.5v1.5h-1v7h7v-1H11V15H1z"/>"#,
    ),
    (
        "mylianpc-play-symbolic",
        r#"<path d="M4 2l10 6-10 6z"/>"#,
    ),
];

fn svg(body: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" \
         width=\"16\" height=\"16\" viewBox=\"0 0 16 16\" fill=\"#2e3436\">{body}</svg>\n"
    )
}

/// Writes the icons to a private runtime folder and adds it to the display's
/// icon theme search path. Failures only cost the icons, never the window.
pub fn install(display: &gtk::gdk::Display) {
    let dir = gtk::glib::user_runtime_dir().join("mylianpc-ui-icons");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for (name, body) in ICONS {
        let path = dir.join(format!("{name}.svg"));
        let contents = svg(body);
        let current = std::fs::read_to_string(&path).ok();
        if current.as_deref() != Some(contents.as_str()) {
            let _ = std::fs::write(&path, contents);
        }
    }
    gtk::IconTheme::for_display(display).add_search_path(&dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_symbolic_and_well_formed() {
        for (name, body) in ICONS {
            assert!(name.starts_with("mylianpc-") && name.ends_with("-symbolic"));
            let document = svg(body);
            assert!(document.starts_with("<svg") && document.trim_end().ends_with("</svg>"));
            assert_eq!(body.matches('<').count(), body.matches('>').count());
        }
    }
}
