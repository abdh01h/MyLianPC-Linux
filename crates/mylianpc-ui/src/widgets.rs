//! Small shared helpers: inline messages and metric formatting.

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::Label;

use mylianpc_hardware::sensors::Snapshot;

pub fn message_label() -> Label {
    let label = Label::new(None);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_selectable(true);
    label.set_focusable(false);
    label.add_css_class("value-muted");
    // Empty messages take no space; they appear when there is something to say.
    label.set_visible(false);
    label
}

pub fn show_info(label: &Label, message: impl Into<String>) {
    label.remove_css_class("error-text");
    let message = message.into();
    label.set_visible(!message.is_empty());
    label.set_text(&message);
}

pub fn show_error(label: &Label, message: impl Into<String>) {
    label.add_css_class("error-text");
    label.set_visible(true);
    label.set_text(&message.into());
}

pub fn metric(snapshot: &Snapshot, key: &str, unit: &str, decimals: usize) -> String {
    match snapshot.values.get(key) {
        Some(value) => {
            if unit.is_empty() {
                format!("{value:.decimals$}")
            } else {
                format!("{value:.decimals$} {unit}")
            }
        }
        None => "—".to_string(),
    }
}

pub fn percent(snapshot: &Snapshot, key: &str) -> f64 {
    snapshot
        .values
        .get(key)
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 100.0)
}

pub fn rate_text(bytes_per_second: f64) -> String {
    mylianpc_core::network::rate_text(bytes_per_second)
}
