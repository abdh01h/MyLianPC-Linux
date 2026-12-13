//! Service settings, header LED counts and diagnostics.

use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Orientation, ScrolledWindow, SpinButton, Switch, TextView};

use crate::client;
use crate::ui_kit::{self, page, Tone};

pub fn build() -> gtk::Widget {
    let (scroller, content) = page(
        "Settings",
        "How the service samples sensors and drives the devices, plus a diagnostics report for bug reports.",
    );

    let settings = match client::settings() {
        Ok(settings) => settings,
        Err(error) => {
            content.append(&ui_kit::unavailable("Settings are unavailable", &error));
            return scroller.upcast();
        }
    };
    let zones = client::zones().unwrap_or_default();

    // ------------------------------------------------------------- service
    let (service_card, service_body, _) = ui_kit::card_with_header("Service", None);
    let rows = GtkBox::new(Orientation::Vertical, 0);
    let sensor_interval = SpinButton::with_range(500.0, 10_000.0, 100.0);
    sensor_interval.set_value(settings.sensor_interval_ms as f64);
    sensor_interval.set_width_chars(6);
    rows.append(&ui_kit::setting_row(
        "Sensor interval (ms)",
        "How often CPU, GPU, memory and storage readings refresh, from 500 to 10000 ms.",
        &sensor_interval,
    ));
    let save_flash = Switch::new();
    save_flash.set_active(settings.save_motherboard_lighting_to_flash);
    rows.append(&ui_kit::setting_row(
        "Save motherboard lighting to flash",
        "Effects survive a power cycle without software. Per-LED gradients are never stored in flash.",
        &save_flash,
    ));
    let fan_lighting = Switch::new();
    fan_lighting.set_active(settings.cooler_fan_lighting);
    rows.append(&ui_kit::setting_row(
        "Light the radiator fans with the pump ring",
        "Experimental. When off, the radiator fan LEDs stay dark. The service turns this off by itself if the cooler rejects it.",
        &fan_lighting,
    ));
    service_body.append(&rows);

    // ----------------------------------------------------------- LED counts
    let (led_card, led_body, _) = ui_kit::card_with_header(
        "ARGB header LED counts",
        Some("Used by per-LED effects: gradient, rainbow, rainbow wave and wave."),
    );
    let mut led_counts = Vec::new();
    let addressable: Vec<_> = zones
        .iter()
        .filter(|zone| zone.led_count_configurable)
        .collect();
    if addressable.is_empty() {
        led_body.append(&ui_kit::notice(
            "info",
            "No configurable ARGB headers were reported.",
        ));
    } else {
        let led_rows = GtkBox::new(Orientation::Vertical, 0);
        for zone in addressable {
            let spin = SpinButton::with_range(1.0, 256.0, 1.0);
            spin.set_width_chars(4);
            spin.set_value(
                settings
                    .zone_led_counts
                    .get(&zone.id)
                    .copied()
                    .unwrap_or(zone.led_count)
                    .clamp(1, 256) as f64,
            );
            led_rows.append(&ui_kit::setting_row(&zone.name, "", &spin));
            led_counts.push((zone.id.clone(), spin));
        }
        led_body.append(&led_rows);
    }

    let columns = ui_kit::adaptive_columns(820);
    service_card.set_hexpand(true);
    led_card.set_hexpand(true);
    service_card.set_valign(gtk::Align::Start);
    led_card.set_valign(gtk::Align::Start);
    columns.append(&service_card);
    columns.append(&led_card);
    content.append(&columns);

    let apply_bar = GtkBox::new(Orientation::Horizontal, 12);
    let apply_hint = ui_kit::wrapped(
        "Changes take effect when you apply them. LED counts apply to the next lighting change.",
        "field-hint",
    );
    apply_hint.set_hexpand(true);
    apply_hint.set_valign(gtk::Align::Center);
    let apply = ui_kit::primary_button("Apply settings");
    apply_bar.append(&apply_hint);
    apply_bar.append(&apply);
    content.append(&apply_bar);

    // ---------------------------------------------------------- diagnostics
    let (diagnostics_card, diagnostics_body, diagnostics_actions) = ui_kit::card_with_header(
        "Diagnostics",
        Some("A plain-text report of the service, devices and sensors. Attach it to bug reports."),
    );
    let refresh = ui_kit::icon_button("mylianpc-refresh-symbolic", "Refresh the report");
    let copy = ui_kit::icon_label_button("mylianpc-copy-symbolic", "Copy", "btn-secondary");
    let toggle = ui_kit::ghost_button("Show report");
    diagnostics_actions.append(&toggle);
    diagnostics_actions.append(&refresh);
    diagnostics_actions.append(&copy);
    let diagnostics = TextView::new();
    diagnostics.set_monospace(true);
    diagnostics.set_editable(false);
    diagnostics.set_wrap_mode(gtk::WrapMode::WordChar);
    let diagnostics_scroller = ScrolledWindow::builder()
        .min_content_height(260)
        .child(&diagnostics)
        .build();
    diagnostics_scroller.add_css_class("text-frame");
    diagnostics_scroller.set_visible(false);
    diagnostics_body.append(&diagnostics_scroller);
    content.append(&diagnostics_card);

    {
        let sensor_interval = sensor_interval.clone();
        let save_flash = save_flash.clone();
        let fan_lighting = fan_lighting.clone();
        apply.connect_clicked(move |button| {
            // Start from the stored settings so unrelated fields (e.g. the
            // controlled-fan list) are not reset to their defaults.
            let mut update = client::settings().unwrap_or_default();
            update.sensor_interval_ms = sensor_interval.value().round() as u64;
            update.save_motherboard_lighting_to_flash = save_flash.is_active();
            update.cooler_fan_lighting = fan_lighting.is_active();
            for (zone_id, spin) in &led_counts {
                update
                    .zone_led_counts
                    .insert(zone_id.clone(), spin.value().round() as usize);
            }
            button.set_sensitive(false);
            ui_kit::toast("Applying settings…", Tone::Info);
            let button = button.clone();
            let save_flash = save_flash.clone();
            let fan_lighting = fan_lighting.clone();
            client::run_async(
                move || {
                    let result = client::update_settings(update);
                    let current = client::settings().ok();
                    (result, current)
                },
                move |(result, current)| {
                    button.set_sensitive(true);
                    if let Some(current) = current {
                        save_flash.set_active(current.save_motherboard_lighting_to_flash);
                        fan_lighting.set_active(current.cooler_fan_lighting);
                    }
                    ui_kit::toast_result(&result);
                },
            );
        });
    }
    let load_report: Rc<dyn Fn(bool)> = {
        let diagnostics = diagnostics.clone();
        Rc::new(move |announce: bool| {
            let diagnostics = diagnostics.clone();
            client::run_async(client::diagnostics, move |result| match result {
                Ok(text) => {
                    diagnostics.buffer().set_text(&text);
                    if announce {
                        ui_kit::toast("Diagnostics refreshed.", Tone::Success);
                    }
                }
                Err(error) => ui_kit::toast(&error, Tone::Error),
            });
        })
    };
    load_report(false);
    {
        let load_report = Rc::clone(&load_report);
        refresh.connect_clicked(move |_| load_report(true));
    }
    {
        let diagnostics_scroller = diagnostics_scroller.clone();
        toggle.connect_clicked(move |button| {
            let show = !diagnostics_scroller.is_visible();
            diagnostics_scroller.set_visible(show);
            button.set_label(if show { "Hide report" } else { "Show report" });
        });
    }
    {
        let diagnostics = diagnostics.clone();
        copy.connect_clicked(move |_| {
            let buffer = diagnostics.buffer();
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(&text);
                ui_kit::toast("Diagnostics copied to the clipboard.", Tone::Success);
            } else {
                ui_kit::toast("No display clipboard is available.", Tone::Error);
            }
        });
    }

    scroller.upcast()
}
