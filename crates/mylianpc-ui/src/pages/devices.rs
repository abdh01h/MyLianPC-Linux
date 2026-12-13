//! Adapter status, capabilities and recovery actions.

use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Orientation};

use mylianpc_core::device::DeviceStatus;

use crate::client;
use crate::ui_kit::{self, label, page_with_actions, Tone, WrapBox};

fn device_icon(id: &str) -> &'static str {
    match id {
        "lianli-hydroshift2" => "mylianpc-cooling-symbolic",
        "gigabyte-fusion2" => "mylianpc-lighting-symbolic",
        "corsair-dram" => "mylianpc-memory-symbolic",
        "sensors" => "mylianpc-dashboard-symbolic",
        _ => "mylianpc-devices-symbolic",
    }
}

pub fn build() -> gtk::Widget {
    let (scroller, content, header_actions) = page_with_actions(
        "Devices",
        "Everything MyLianPC owns, with the capabilities each adapter really supports.",
    );

    let rescan =
        ui_kit::icon_label_button("mylianpc-refresh-symbolic", "Rescan hardware", "btn-secondary");
    rescan.set_tooltip_text(Some("Look for devices again and reconnect any that dropped"));
    let reapply = ui_kit::secondary_button("Re-apply profile");
    reapply.set_tooltip_text(Some("Send the active profile to every device again"));
    header_actions.append(&rescan);
    header_actions.append(&reapply);

    let list = GtkBox::new(Orientation::Vertical, ui_kit::SECTION_GAP);
    content.append(&list);
    let list = Rc::new(list);

    let populate: Rc<dyn Fn()> = {
        let list = Rc::clone(&list);
        Rc::new(move || {
            let list = Rc::clone(&list);
            client::run_async(client::status, move |status| populate(&list, status));
        })
    };
    populate();
    {
        // Refresh whenever the page is shown, so states are never stale.
        let populate = Rc::clone(&populate);
        scroller.connect_map(move |_| populate());
    }
    for (button, start, work) in [
        (
            &rescan,
            "Rescanning hardware…",
            client::rescan as fn() -> Result<String, String>,
        ),
        (&reapply, "Re-applying the active profile…", client::reapply),
    ] {
        let populate = Rc::clone(&populate);
        let buttons = [rescan.clone(), reapply.clone()];
        button.connect_clicked(move |_| {
            for button in &buttons {
                button.set_sensitive(false);
            }
            ui_kit::toast(start, Tone::Info);
            let populate = Rc::clone(&populate);
            let buttons = buttons.clone();
            client::run_async(work, move |result| {
                for button in &buttons {
                    button.set_sensitive(true);
                }
                ui_kit::toast_result(&result);
                populate();
            });
        });
    }

    scroller.upcast()
}

fn clear(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn section(title: &str, body: &impl IsA<gtk::Widget>) -> GtkBox {
    let box_ = GtkBox::new(Orientation::Vertical, 8);
    box_.append(&label(title, "field-label"));
    box_.append(body);
    box_
}

fn populate(list: &GtkBox, status: Result<client::ServiceStatus, String>) {
    clear(list);
    let status = match status {
        Ok(status) => status,
        Err(error) => {
            list.append(&ui_kit::unavailable("The service is unavailable", &error));
            return;
        }
    };
    for device in &status.devices {
        list.append(&device_card(device));
    }
}

fn device_card(device: &DeviceStatus) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 16);
    card.add_css_class("card");

    let head = GtkBox::new(Orientation::Horizontal, 14);
    let icon_tile = GtkBox::new(Orientation::Horizontal, 0);
    icon_tile.add_css_class("device-icon");
    icon_tile.set_valign(gtk::Align::Center);
    icon_tile.append(&ui_kit::icon(device_icon(&device.id), 20));
    head.append(&icon_tile);
    let titles = GtkBox::new(Orientation::Vertical, 2);
    titles.set_hexpand(true);
    titles.set_valign(gtk::Align::Center);
    let title = label(&device.name, "row-title");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titles.append(&title);
    titles.append(&label(
        &format!("{} · {}", device.manufacturer, device.kind),
        "row-subtitle",
    ));
    head.append(&titles);
    let state = ui_kit::pill_for_state(&format!("{:?}", device.state).to_lowercase());
    head.append(&state);
    card.append(&head);

    let facts = GtkBox::new(Orientation::Horizontal, 16);
    facts.set_homogeneous(true);
    facts.add_css_class("stat-row");
    for (caption, value) in [
        ("Firmware", device.firmware.clone()),
        ("Connection", device.location.clone()),
        ("Adapter", Some(device.id.clone())),
    ] {
        let (stat, text) = ui_kit::stat(caption);
        text.remove_css_class("stat-small");
        text.add_css_class("kv-value");
        let value = value.unwrap_or_else(|| "—".to_string());
        text.set_text(&value);
        text.set_tooltip_text(Some(&value));
        facts.append(&stat);
    }
    card.append(&facts);

    let details = GtkBox::new(Orientation::Vertical, 14);
    if !device.zones.is_empty() {
        let zones = WrapBox::new(6, 6);
        for zone in &device.zones {
            zones.append(&label(
                &format!(
                    "{} · {} LED{}",
                    zone.name,
                    zone.led_count,
                    if zone.led_count == 1 { "" } else { "s" }
                ),
                "tag",
            ));
        }
        details.append(&section("Lighting zones", &zones));
    }
    if !device.fans.is_empty() {
        let fans = WrapBox::new(6, 6);
        for fan in &device.fans {
            fans.append(&label(
                &format!(
                    "{} · {}{}",
                    fan.name,
                    fan.rpm
                        .map(|rpm| format!("{rpm:.0} RPM"))
                        .unwrap_or_else(|| "—".to_string()),
                    if fan.controllable { "" } else { " · monitor only" }
                ),
                "tag",
            ));
        }
        details.append(&section("Fans and pump", &fans));
    }
    if !device.capabilities.is_empty() {
        let capabilities = WrapBox::new(6, 6);
        for capability in &device.capabilities {
            capabilities.append(&label(capability, "tag tag-accent"));
        }
        details.append(&section("Supports", &capabilities));
    }
    if !device.dependencies.is_empty() {
        details.append(&ui_kit::wrapped(
            &format!("Requires {}", device.dependencies.join(" · ")),
            "field-hint",
        ));
    }
    card.append(&details);

    for warning in &device.warnings {
        card.append(&ui_kit::notice("warning", warning));
    }
    if let Some(error) = &device.error {
        card.append(&ui_kit::notice("error", error));
    }
    if let Some(troubleshooting) = &device.troubleshooting {
        card.append(&ui_kit::notice("info", troubleshooting));
    }
    card
}
