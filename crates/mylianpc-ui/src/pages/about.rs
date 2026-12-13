//! About page: version, licence and project links.

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, LinkButton, Orientation};

use crate::client;
use crate::ui_kit::{self, label, page, pill, wrapped, WrapBox};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "https://github.com/abdh01h/MyLianPC-Linux";
const LICENSE_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";

pub fn build() -> gtk::Widget {
    let (scroller, content) = page("About", "Version, licence and project information.");

    // ------------------------------------------------------------- identity
    let identity = GtkBox::new(Orientation::Horizontal, 20);
    identity.add_css_class("card");
    let logo = crate::logo(64);
    logo.set_valign(gtk::Align::Start);
    identity.append(&logo);
    let text = GtkBox::new(Orientation::Vertical, 8);
    text.set_hexpand(true);
    let name_row = GtkBox::new(Orientation::Horizontal, 10);
    name_row.append(&label("MyLianPC Linux", "about-name"));
    let version_pill = pill(&format!("v{VERSION}"), "pill-muted");
    name_row.append(&version_pill);
    text.append(&name_row);
    text.append(&wrapped(
        "Native hardware control for the GIGABYTE B850 AORUS ELITE WIFI7, Lian Li HydroShift II \
         LCD-C and Corsair Vengeance RGB DDR5. The service owns the hardware; this window is a \
         thin client.",
        "value-muted",
    ));
    let tags = WrapBox::new(6, 6);
    tags.append(&pill("GPL-3.0-or-later", "pill-accent"));
    tags.append(&pill("Rust · GTK 4", "pill-muted"));
    text.append(&tags);
    identity.append(&text);
    content.append(&identity);

    // ----------------------------------------------------- licence + links
    let columns = ui_kit::card_grid(2);

    let (license_card, license_body, _) = ui_kit::card_with_header("Licence", None);
    license_body.append(&wrapped(
        "MyLianPC Linux is free software: you can run it for any purpose, study it, share it and \
         change it.",
        "value-muted",
    ));
    license_body.append(&wrapped(
        "If you distribute it or a modified version, it must stay under the GNU General Public \
         License version 3 (or later) and the corresponding source must be available. There is \
         no warranty.",
        "value-muted",
    ));
    let license_link = LinkButton::with_label(LICENSE_URL, "Read the GNU GPL v3");
    style_link(&license_link);
    license_body.append(&license_link);
    license_card.set_size_request(280, -1);
    columns.insert(&license_card, -1);

    let (links_card, links_body, _) = ui_kit::card_with_header("Project", None);
    links_body.append(&wrapped(
        "The source code, documentation and issue tracker live on GitHub.",
        "value-muted",
    ));
    let links = ui_kit::toolbar();
    for (uri, text) in [
        (REPO, "Source code"),
        ("https://github.com/abdh01h/MyLianPC-Linux/issues", "Report an issue"),
        ("https://github.com/abdh01h/MyLianPC-Linux#readme", "Documentation"),
    ] {
        let link = LinkButton::with_label(uri, text);
        style_link(&link);
        links.append(&link);
    }
    links_body.append(&links);
    links_card.set_size_request(280, -1);
    columns.insert(&links_card, -1);
    content.append(&columns);

    // -------------------------------------------------------------- service
    let (service_card, service_body, _) = ui_kit::card_with_header(
        "Service",
        Some("The service is the only process that touches hardware. This window talks to it over a local socket."),
    );
    let (facts, values) = ui_kit::stat_row(&["Window", "Service", "Devices", "Active profile"]);
    values[0].set_text(VERSION);
    service_body.append(&facts);
    let socket = ui_kit::selectable(
        &format!("Socket {}", mylianpc_core::ipc::socket_path().display()),
        "field-hint",
    );
    service_body.append(&socket);
    let status_notice = GtkBox::new(Orientation::Vertical, 0);
    service_body.append(&status_notice);
    content.append(&service_card);

    client::run_async(client::status, move |result| match result {
        Ok(status) => {
            values[1].set_text(&status.version);
            values[2].set_text(&status.devices.len().to_string());
            values[3].set_text(status.active_profile_name.as_deref().unwrap_or("None"));
        }
        Err(error) => {
            values[1].set_text("Unreachable");
            status_notice.append(&ui_kit::notice(
                "error",
                &format!("{error}. Start it with: sudo systemctl start mylianpc"),
            ));
        }
    });

    scroller.upcast()
}

fn style_link(link: &LinkButton) {
    link.add_css_class("btn");
    link.add_css_class("btn-secondary");
    link.set_halign(gtk::Align::Start);
    link.set_valign(gtk::Align::Center);
}
