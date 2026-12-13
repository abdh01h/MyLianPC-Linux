//! Pump and radiator-fan curves with a preset picker and a live curve preview.

use std::cell::Cell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, DropDown, Grid, Label, Orientation, SpinButton, ToggleButton};

use mylianpc_core::fan::{presets, CurvePoint, FanCurve, TemperatureSource};
use mylianpc_core::metrics;
use mylianpc_hardware::sensors::Snapshot;

use crate::client;
use crate::ui_kit::{self, field, label, page, CurvePreview, Tone};
use crate::widgets::{message_label, metric, show_error, show_info};

const TARGETS: [&str; 2] = ["hydroshift:pump", "hydroshift:fans"];
const DESCRIPTIONS: [&str; 5] = [
    "Quiet, ramps late",
    "Quiet chassis curve",
    "Recommended",
    "Lower temperatures",
    "Full speed",
];
const SOURCES: [&str; 3] = ["Coolant", "CPU package", "GPU core"];

fn source_index(source: TemperatureSource) -> u32 {
    match source {
        TemperatureSource::Coolant => 0,
        TemperatureSource::CpuPackage => 1,
        TemperatureSource::GpuCore => 2,
    }
}

fn source_at(index: u32) -> TemperatureSource {
    match index {
        1 => TemperatureSource::CpuPackage,
        2 => TemperatureSource::GpuCore,
        _ => TemperatureSource::Coolant,
    }
}

/// Sends curves on a worker thread; the buttons stay disabled meanwhile.
fn send_curves(
    buttons: &[Button],
    start: &str,
    work: impl FnOnce() -> Result<String, String> + Send + 'static,
    done: impl Fn(&Result<String, String>) + 'static,
) {
    for button in buttons {
        button.set_sensitive(false);
    }
    ui_kit::toast(start, Tone::Info);
    let buttons = buttons.to_vec();
    client::run_async(work, move |result| {
        for button in &buttons {
            button.set_sensitive(true);
        }
        done(&result);
        ui_kit::toast_result(&result);
    });
}

pub fn build() -> gtk::Widget {
    let (scroller, content) = page(
        "Cooling",
        "The pump and radiator fans follow coolant, CPU or GPU temperature. Every curve reaches 100% by 90 °C.",
    );

    let info = match client::cooling() {
        Ok(info) => info,
        Err(error) => {
            content.append(&ui_kit::unavailable("Cooling is unavailable", &error));
            return scroller.upcast();
        }
    };
    let current = info
        .curves
        .get(TARGETS[0])
        .or_else(|| info.defaults.get(TARGETS[0]))
        .cloned()
        .unwrap_or_else(|| presets::balanced(TemperatureSource::Coolant));

    // ----------------------------------------------------------------- live
    let (live_card, live_body, _) = ui_kit::card_with_header("Live readings", None);
    let (live_row, live) = ui_kit::stat_row(&["Coolant", "Pump", "Radiator fans", "CPU", "GPU"]);
    live_row.remove_css_class("stat-row");
    live_body.append(&live_row);
    content.append(&live_card);

    // -------------------------------------------------------------- presets
    let (preset_card, preset_body, _) = ui_kit::card_with_header(
        "Presets",
        Some("A preset sets the same curve for the pump and the radiator fans."),
    );
    let preset_row = ui_kit::CardGrid::new(5, 118, 8);
    let active_preset = presets::name_of(&current)
        .and_then(|name| presets::ALL.iter().position(|(preset, _)| *preset == name));
    let mut preset_buttons = Vec::new();
    let mut first: Option<ToggleButton> = None;
    for (index, (name, _)) in presets::ALL.iter().enumerate() {
        let button = ToggleButton::new();
        button.add_css_class("preset");
        let body = GtkBox::new(Orientation::Vertical, 3);
        let title = label(if *name == "Maximum cooling" { "Maximum" } else { name }, "preset-title");
        title.set_xalign(0.5);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let detail = label(DESCRIPTIONS[index], "preset-detail");
        detail.set_xalign(0.5);
        detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
        body.append(&title);
        body.append(&detail);
        button.set_child(Some(&body));
        if let Some(first) = &first {
            button.set_group(Some(first));
        } else {
            first = Some(button.clone());
        }
        button.set_active(active_preset == Some(index));
        preset_row.append(&button);
        preset_buttons.push(button);
    }
    preset_body.append(&preset_row);
    let preset_controls = GtkBox::new(Orientation::Horizontal, 12);
    let preset_source = DropDown::from_strings(&SOURCES);
    preset_source.set_selected(source_index(current.source));
    let source_row = GtkBox::new(Orientation::Horizontal, 10);
    let source_label = label("Follow", "field-label");
    source_row.append(&source_label);
    source_row.append(&preset_source);
    preset_controls.append(&source_row);
    let preset_state = label(
        if active_preset.is_some() {
            ""
        } else {
            "A custom curve is active."
        },
        "field-hint",
    );
    preset_state.set_hexpand(true);
    preset_controls.append(&preset_state);
    let apply_preset = ui_kit::primary_button("Apply preset");
    apply_preset.set_sensitive(active_preset.is_some());
    preset_controls.append(&apply_preset);
    preset_body.append(&preset_controls);
    content.append(&preset_card);

    // --------------------------------------------------------------- custom
    let (form_card, form_body, _) = ui_kit::card_with_header(
        "Custom curve",
        Some("Duty rises straight away and falls only after the hysteresis."),
    );
    let source = DropDown::from_strings(&SOURCES);
    source.set_selected(source_index(current.source));
    let count = SpinButton::with_range(2.0, 8.0, 1.0);
    let minimum = SpinButton::with_range(0.0, 100.0, 1.0);
    let hysteresis = SpinButton::with_range(0.0, 10.0, 0.5);
    hysteresis.set_digits(1);
    let failsafe = SpinButton::with_range(50.0, 100.0, 1.0);
    count.set_value(current.points.len().clamp(2, 8) as f64);
    minimum.set_value(current.minimum_duty_percent as f64);
    hysteresis.set_value(current.hysteresis_c);
    failsafe.set_value(current.failsafe_duty_percent as f64);

    let settings = Grid::new();
    settings.set_column_spacing(12);
    settings.set_row_spacing(12);
    settings.set_column_homogeneous(true);
    settings.attach(&field("Temperature source", &source), 0, 0, 2, 1);
    settings.attach(&field("Points", &count), 2, 0, 1, 1);
    settings.attach(&field("Minimum duty %", &minimum), 0, 1, 1, 1);
    settings.attach(&field("Hysteresis °C", &hysteresis), 1, 1, 1, 1);
    settings.attach(&field("Sensor lost %", &failsafe), 2, 1, 1, 1);
    failsafe.set_tooltip_text(Some("Duty used when the temperature reading is missing or implausible"));
    form_body.append(&settings);
    form_body.append(&ui_kit::separator());

    let points_grid = Grid::new();
    points_grid.set_row_spacing(6);
    points_grid.set_column_spacing(12);
    points_grid.attach(&label("Point", "field-label"), 0, 0, 1, 1);
    points_grid.attach(&label("Temperature °C", "field-label"), 1, 0, 1, 1);
    points_grid.attach(&label("Duty %", "field-label"), 2, 0, 1, 1);
    let mut temperatures = Vec::new();
    let mut duties = Vec::new();
    let mut numbers: Vec<Label> = Vec::new();
    for index in 0..8 {
        let number = label(&format!("{}", index + 1), "kv-key");
        number.set_xalign(0.5);
        let temperature = SpinButton::with_range(0.0, 110.0, 1.0);
        let duty = SpinButton::with_range(0.0, 100.0, 1.0);
        temperature.set_hexpand(true);
        duty.set_hexpand(true);
        let point = current.points.get(index).copied().unwrap_or(CurvePoint {
            temperature_c: 100.0,
            duty_percent: 100,
        });
        temperature.set_value(point.temperature_c);
        duty.set_value(point.duty_percent as f64);
        points_grid.attach(&number, 0, (index + 1) as i32, 1, 1);
        points_grid.attach(&temperature, 1, (index + 1) as i32, 1, 1);
        points_grid.attach(&duty, 2, (index + 1) as i32, 1, 1);
        numbers.push(number);
        temperatures.push(temperature);
        duties.push(duty);
    }
    let set_visible: Rc<dyn Fn(usize)> = {
        let temperatures = temperatures.clone();
        let duties = duties.clone();
        Rc::new(move |count: usize| {
            for index in 0..8 {
                let visible = index < count;
                numbers[index].set_visible(visible);
                temperatures[index].set_visible(visible);
                duties[index].set_visible(visible);
            }
        })
    };
    set_visible(count.value() as usize);
    form_body.append(&points_grid);
    let message = message_label();
    form_body.append(&message);

    let form_actions = ui_kit::action_bar();
    let restore = ui_kit::ghost_button("Restore Balanced");
    restore.set_tooltip_text(Some("Return both curves to the Balanced preset on coolant"));
    let apply_custom = ui_kit::primary_button("Apply custom curve");
    form_actions.append(&restore);
    form_actions.append(&apply_custom);
    form_body.append(&form_actions);

    let (preview_card, preview_body, _) = ui_kit::card_with_header(
        "Curve preview",
        Some("The dashed marker is the current temperature; the red band is the 90 °C limit."),
    );
    let (curve_preview, curve_area) = CurvePreview::new();
    preview_body.append(&curve_area);
    preview_body.set_vexpand(true);

    let columns = ui_kit::adaptive_columns(820);
    form_card.set_hexpand(true);
    preview_card.set_hexpand(true);
    columns.set_stretch(true);
    columns.append(&form_card);
    columns.append(&preview_card);
    content.append(&columns);
    let curve_preview = Rc::new(curve_preview);

    let build_points: Rc<dyn Fn() -> Vec<CurvePoint>> = {
        let temperatures = temperatures.clone();
        let duties = duties.clone();
        let count = count.clone();
        Rc::new(move || {
            let count = count.value() as usize;
            (0..count)
                .map(|index| CurvePoint {
                    temperature_c: temperatures[index].value(),
                    duty_percent: duties[index].value().round() as i32,
                })
                .collect()
        })
    };
    let update_points: Rc<dyn Fn()> = {
        let build_points = Rc::clone(&build_points);
        let curve_preview = Rc::clone(&curve_preview);
        let minimum = minimum.clone();
        Rc::new(move || {
            curve_preview.update_points(build_points(), minimum.value().round() as i32);
        })
    };
    update_points();
    {
        let set_visible = Rc::clone(&set_visible);
        let update_points = Rc::clone(&update_points);
        count.connect_value_notify(move |count| {
            set_visible(count.value() as usize);
            update_points();
        });
    }
    for spin in temperatures.iter().chain(duties.iter()).chain([&minimum]) {
        let update_points = Rc::clone(&update_points);
        spin.connect_value_changed(move |_| update_points());
    }

    // A preset tile only arms the Apply button; nothing changes until then.
    for button in &preset_buttons {
        let apply_preset = apply_preset.clone();
        let preset_state = preset_state.clone();
        button.connect_toggled(move |button| {
            if button.is_active() {
                apply_preset.set_sensitive(true);
                preset_state.set_text("");
            }
        });
    }

    // ---------------------------------------------------------------- actions
    let action_buttons = vec![apply_preset.clone(), apply_custom.clone(), restore.clone()];
    {
        let preset_buttons = preset_buttons.clone();
        let preset_source = preset_source.clone();
        let action_buttons = action_buttons.clone();
        apply_preset.connect_clicked(move |_| {
            let Some(index) = preset_buttons.iter().position(|button| button.is_active()) else {
                ui_kit::toast("Choose a preset first.", Tone::Error);
                return;
            };
            let (name, builder) = presets::ALL[index];
            let source = source_at(preset_source.selected());
            let curves = TARGETS
                .iter()
                .map(|target| (target.to_string(), builder(source)))
                .collect();
            send_curves(
                &action_buttons,
                &format!("Applying the {name} preset…"),
                move || client::set_cooling(curves),
                |_| {},
            );
        });
    }
    {
        let message = message.clone();
        let build_points = Rc::clone(&build_points);
        let source = source.clone();
        let minimum = minimum.clone();
        let hysteresis = hysteresis.clone();
        let failsafe = failsafe.clone();
        let action_buttons = action_buttons.clone();
        let preset_buttons = preset_buttons.clone();
        let preset_state = preset_state.clone();
        let apply_preset = apply_preset.clone();
        apply_custom.connect_clicked(move |_| {
            let curve = FanCurve {
                source: source_at(source.selected()),
                points: build_points(),
                minimum_duty_percent: minimum.value().round() as i32,
                hysteresis_c: hysteresis.value(),
                failsafe_duty_percent: failsafe.value().round() as i32,
            };
            let problems = curve.validate();
            if !problems.is_empty() {
                show_error(&message, problems.join("\n"));
                return;
            }
            show_info(&message, "");
            let matched = presets::name_of(&curve)
                .and_then(|name| presets::ALL.iter().position(|(preset, _)| *preset == name));
            let curves = TARGETS
                .iter()
                .map(|target| (target.to_string(), curve.clone()))
                .collect();
            let preset_buttons = preset_buttons.clone();
            let preset_state = preset_state.clone();
            let apply_preset = apply_preset.clone();
            send_curves(
                &action_buttons,
                "Applying the custom curve…",
                move || client::set_cooling(curves),
                move |result| {
                    if result.is_ok() && matched.is_none() {
                        for button in &preset_buttons {
                            button.set_active(false);
                        }
                        apply_preset.set_sensitive(false);
                        preset_state.set_text("A custom curve is active.");
                    }
                },
            );
        });
    }
    {
        let action_buttons = action_buttons.clone();
        let preset_buttons = preset_buttons.clone();
        restore.connect_clicked(move |_| {
            let preset_buttons = preset_buttons.clone();
            send_curves(
                &action_buttons,
                "Restoring the Balanced curves…",
                client::restore_cooling,
                move |result| {
                    if result.is_ok() {
                        if let Some(button) = preset_buttons.get(2) {
                            button.set_active(true);
                        }
                    }
                },
            );
        });
    }

    // ------------------------------------------------------------------ live
    {
        let busy = Rc::new(Cell::new(false));
        let refresh_live = {
            let source = source.clone();
            let curve_preview = Rc::clone(&curve_preview);
            let busy = Rc::clone(&busy);
            move || {
                if busy.replace(true) {
                    return;
                }
                let live = live.clone();
                let source = source.clone();
                let curve_preview = Rc::clone(&curve_preview);
                let busy = Rc::clone(&busy);
                client::run_async(client::sensors, move |result| {
                    busy.set(false);
                    apply_live(&live, &result);
                    let current = result
                        .as_ref()
                        .ok()
                        .and_then(|snapshot| live_temp(snapshot, source.selected()));
                    curve_preview.update_current(current);
                });
            }
        };
        refresh_live();
        {
            let curve_preview = Rc::clone(&curve_preview);
            source.connect_selected_notify(move |source| {
                let selected = source.selected();
                let curve_preview = Rc::clone(&curve_preview);
                client::run_async(client::sensors, move |result| {
                    let current = result
                        .as_ref()
                        .ok()
                        .and_then(|snapshot| live_temp(snapshot, selected));
                    curve_preview.update_current(current);
                });
            });
        }
        gtk::glib::timeout_add_seconds_local(2, move || {
            refresh_live();
            gtk::glib::ControlFlow::Continue
        });
    }

    scroller.upcast()
}

fn live_temp(snapshot: &Snapshot, selected: u32) -> Option<f64> {
    match selected {
        1 => snapshot.values.get(metrics::CPU_TEMP).copied(),
        2 => snapshot.values.get(metrics::GPU_TEMP).copied(),
        _ => snapshot.values.get(metrics::COOLANT_TEMP).copied(),
    }
}

fn apply_live(values: &[Label], result: &Result<Snapshot, String>) {
    let Ok(snapshot) = result else {
        for value in values {
            value.set_text("—");
        }
        return;
    };
    let fans: Vec<f64> = [metrics::AIO_FAN1, metrics::AIO_FAN2, metrics::AIO_FAN3]
        .iter()
        .filter_map(|key| snapshot.values.get(*key).copied())
        .collect();
    let fans_text = if fans.is_empty() {
        "—".to_string()
    } else {
        format!(
            "{:.0} RPM",
            fans.iter().sum::<f64>() / fans.len() as f64
        )
    };
    let texts = [
        metric(snapshot, metrics::COOLANT_TEMP, "°C", 1),
        metric(snapshot, metrics::PUMP_RPM, "RPM", 0),
        fans_text,
        metric(snapshot, metrics::CPU_TEMP, "°C", 1),
        metric(snapshot, metrics::GPU_TEMP, "°C", 1),
    ];
    for (label, text) in values.iter().zip(texts) {
        label.set_text(&text);
    }
    if let Some(fans_label) = values.get(2) {
        fans_label.set_tooltip_text(Some(
            &fans
                .iter()
                .map(|rpm| format!("{rpm:.0}"))
                .collect::<Vec<_>>()
                .join(" / "),
        ));
    }
}
