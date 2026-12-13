//! LCD theme, media and layout editor with an always-on live preview.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{
    Box as GtkBox, CheckButton, DropDown, Entry, Label, Orientation, SpinButton,
    StringList, Switch, TextView,
};

use mylianpc_core::profile::{
    GaugeStyle, LcdMode, LcdSettings, LcdWidget, TemperatureUnit,
};

use crate::client;
use crate::ui_kit::{self, color_row, field, label, page, ColorField, Tone};
use crate::widgets::{message_label, show_error, show_info};

struct Controls {
    mode: DropDown,
    theme: DropDown,
    media: DropDown,
    background: ColorField,
    text: ColorField,
    accent: ColorField,
    secondary: ColorField,
    font: Entry,
    font_scale: gtk::Scale,
    brightness: gtk::Scale,
    rotation: DropDown,
    refresh: SpinButton,
    unit: DropDown,
    clock_24: Switch,
    gauge: DropDown,
    overlay: Switch,
    metrics: Vec<CheckButton>,
    widgets: TextView,
}

/// The parts of the form that only apply to some modes or themes.
struct Sections {
    theme_field: GtkBox,
    theme_hint: Label,
    media_field: GtkBox,
    overlay_row: GtkBox,
    appearance: GtkBox,
    metrics_card: GtkBox,
    custom_card: GtkBox,
}

pub fn build() -> gtk::Widget {
    let (scroller, content) = page(
        "Cooler LCD",
        "Choose what the pump-head screen shows. The preview uses live sensor readings and the same renderer as the panel.",
    );

    let info = match client::lcd() {
        Ok(info) => info,
        Err(error) => {
            content.append(&ui_kit::unavailable("The LCD is unavailable", &error));
            return scroller.upcast();
        }
    };
    let settings = info.settings.clone();
    let theme_ids: Vec<String> = info.themes.iter().map(|theme| theme.id.clone()).collect();
    let theme_names: Vec<String> = info.themes.iter().map(|theme| theme.name.clone()).collect();
    let theme_descriptions: Vec<String> =
        info.themes.iter().map(|theme| theme.description.clone()).collect();
    let media_files = client::media_list().map(|media| media.files).unwrap_or_default();
    let mut media_names = vec!["(none)".to_string()];
    media_names.extend(media_files.iter().cloned());

    // -------------------------------------------------------------- controls
    let mode = DropDown::from_strings(&["Theme", "Image", "Animation", "Off"]);
    mode.set_selected(match settings.mode {
        LcdMode::Theme => 0,
        LcdMode::Image => 1,
        LcdMode::Animation => 2,
        LcdMode::Off => 3,
    });
    let theme = DropDown::from_strings(
        &theme_names.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    theme.set_selected(
        theme_ids
            .iter()
            .position(|id| id == &settings.theme_id)
            .unwrap_or(0) as u32,
    );
    let media = DropDown::from_strings(
        &media_names.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    if let Some(file) = &settings.media_file {
        if let Some(index) = media_names.iter().position(|name| name == file) {
            media.set_selected(index as u32);
        }
    }
    let background = ColorField::new(settings.background);
    let text = ColorField::new(settings.text_color);
    let accent = ColorField::new(settings.accent);
    let secondary = ColorField::new(settings.secondary);
    let font = Entry::new();
    font.set_text(&settings.font_family);
    font.set_hexpand(true);
    let font_scale = gtk::Scale::with_range(Orientation::Horizontal, 0.5, 2.0, 0.05);
    font_scale.set_value(settings.font_scale.clamp(0.5, 2.0));
    let font_scale_value = label("", "");
    let brightness = gtk::Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
    brightness.set_value(settings.brightness.clamp(0, 100) as f64);
    let brightness_value = label("", "");
    let rotation = DropDown::from_strings(&["0°", "90°", "180°", "270°"]);
    rotation.set_selected(match settings.rotation_degrees {
        90 => 1,
        180 => 2,
        270 => 3,
        _ => 0,
    });
    let refresh = SpinButton::with_range(500.0, 60_000.0, 250.0);
    refresh.set_value(settings.refresh_milliseconds as f64);
    let unit = DropDown::from_strings(&["Celsius", "Fahrenheit"]);
    unit.set_selected(if settings.unit == TemperatureUnit::Fahrenheit { 1 } else { 0 });
    let clock_24 = Switch::new();
    clock_24.set_active(settings.clock_24_hour);
    let gauge = DropDown::from_strings(&["Arc", "Ring", "Bar"]);
    gauge.set_selected(match settings.gauge_style {
        GaugeStyle::Arc => 0,
        GaugeStyle::Ring => 1,
        GaugeStyle::Bar => 2,
    });
    let overlay = Switch::new();
    overlay.set_active(settings.media_overlay);

    let metrics: Vec<CheckButton> = mylianpc_core::metrics::ALL
        .iter()
        .map(|info| {
            let check = CheckButton::with_label(info.label);
            check.set_active(settings.metrics.iter().any(|key| key == info.key));
            check
        })
        .collect();
    let metrics_grid = gtk::Grid::new();
    metrics_grid.set_row_spacing(6);
    metrics_grid.set_column_spacing(20);
    metrics_grid.set_column_homogeneous(true);
    for (index, check) in metrics.iter().enumerate() {
        metrics_grid.attach(check, (index % 2) as i32, (index / 2) as i32, 1, 1);
    }

    let widgets = TextView::new();
    widgets.set_wrap_mode(gtk::WrapMode::WordChar);
    widgets.set_monospace(true);
    widgets
        .buffer()
        .set_text(&serde_json::to_string_pretty(&settings.widgets).unwrap_or_else(|_| "[]".into()));

    // ------------------------------------------------------- preview column
    let preview_card = GtkBox::new(Orientation::Vertical, 14);
    preview_card.add_css_class("card");
    preview_card.set_valign(gtk::Align::Start);
    preview_card.append(&label("Live preview", "card-title"));
    // A fixed-size image, not a GtkPicture: the panel is square and a
    // height-for-width picture with a size request confuses the box layout.
    let picture = gtk::Image::new();
    picture.set_pixel_size(268);
    picture.set_halign(gtk::Align::Center);
    let preview_frame = GtkBox::new(Orientation::Vertical, 0);
    preview_frame.add_css_class("preview-frame");
    preview_frame.append(&picture);
    preview_card.append(&preview_frame);
    let preview_message = message_label();
    preview_card.append(&preview_message);
    let save = ui_kit::primary_button("Save and send to LCD");
    save.set_hexpand(true);
    let preview_refresh =
        ui_kit::icon_button("mylianpc-refresh-symbolic", "Render the preview again");
    let save_row = GtkBox::new(Orientation::Horizontal, 8);
    save_row.append(&save);
    save_row.append(&preview_refresh);
    preview_card.append(&save_row);
    preview_card.append(&ui_kit::wrapped(
        "Edits update the preview only. Brightness and rotation reach the panel when you save.",
        "field-hint",
    ));

    // ---------------------------------------------------------- form column
    let (content_card, content_body, _) = ui_kit::card_with_header("Content", None);
    let mode_row = GtkBox::new(Orientation::Horizontal, 12);
    let mode_field = field("Mode", &mode);
    mode_field.set_size_request(150, -1);
    mode_row.append(&mode_field);
    let theme_field = field("Theme", &theme);
    theme_field.set_hexpand(true);
    let theme_hint = ui_kit::wrapped("", "field-hint");
    theme_field.append(&theme_hint);
    mode_row.append(&theme_field);
    content_body.append(&mode_row);
    let upload = ui_kit::icon_label_button("mylianpc-import-symbolic", "Upload…", "btn-secondary");
    let media_row = GtkBox::new(Orientation::Horizontal, 8);
    media.set_hexpand(true);
    media_row.append(&media);
    media_row.append(&upload);
    let media_field = ui_kit::field_with_hint(
        "Image or animation",
        "PNG, JPEG, BMP, GIF or WebP, up to 25 MB.",
        &media_row,
    );
    content_body.append(&media_field);
    let overlay_row = ui_kit::setting_row(
        "Overlay readings",
        "Draw the clock and CPU/GPU temperatures over the picture.",
        &overlay,
    );
    content_body.append(&overlay_row);

    let (appearance_card, appearance_body, _) = ui_kit::card_with_header("Appearance", None);
    let colours = gtk::Grid::new();
    colours.set_row_spacing(8);
    colours.set_column_spacing(24);
    for (index, (name, field)) in [
        ("Background", &background),
        ("Text", &text),
        ("Accent", &accent),
        ("Secondary", &secondary),
    ]
    .into_iter()
    .enumerate()
    {
        colours.attach(&color_row(name, field), (index % 2) as i32, (index / 2) as i32, 1, 1);
    }
    appearance_body.append(&colours);
    let font_row = GtkBox::new(Orientation::Horizontal, 16);
    let font_field = field("Font family", &font);
    font_field.set_hexpand(true);
    font_row.append(&font_field);
    let scale_field = ui_kit::slider_field("Text size", &font_scale, &font_scale_value);
    scale_field.set_hexpand(true);
    font_row.append(&scale_field);
    appearance_body.append(&font_row);

    let (display_card, display_body, _) = ui_kit::card_with_header("Display", None);
    display_body.append(&ui_kit::slider_field("Brightness", &brightness, &brightness_value));
    let display_grid = gtk::Grid::new();
    display_grid.set_column_spacing(12);
    display_grid.set_row_spacing(12);
    display_grid.set_column_homogeneous(true);
    display_grid.attach(&field("Rotation", &rotation), 0, 0, 1, 1);
    display_grid.attach(&field("Refresh interval (ms)", &refresh), 1, 0, 1, 1);
    display_grid.attach(&field("Temperature unit", &unit), 0, 1, 1, 1);
    display_grid.attach(&field("Gauge style", &gauge), 1, 1, 1, 1);
    display_body.append(&display_grid);
    display_body.append(&ui_kit::setting_row(
        "24-hour clock",
        "Show 18:30 instead of 6:30 PM.",
        &clock_24,
    ));

    let (metrics_card, metrics_body, _) = ui_kit::card_with_header(
        "Tiles",
        Some("Pick the readings for the multi-metric theme; the first six are shown."),
    );
    metrics_body.append(&metrics_grid);

    let (custom_card, custom_body, _) = ui_kit::card_with_header(
        "Custom layout",
        Some("Widgets for the custom theme, as JSON. The preview updates as you type."),
    );
    let widgets_scroller = gtk::ScrolledWindow::builder()
        .min_content_height(180)
        .child(&widgets)
        .build();
    widgets_scroller.add_css_class("text-frame");
    custom_body.append(&widgets_scroller);

    let form = GtkBox::new(Orientation::Vertical, ui_kit::SECTION_GAP);
    form.set_hexpand(true);
    form.append(&content_card);
    form.append(&appearance_card);
    form.append(&display_card);
    form.append(&metrics_card);
    form.append(&custom_card);

    // Preview on the left at a fixed width; the form takes the rest and the
    // two stack when the form would be narrower than 460 px.
    let columns = ui_kit::CardGrid::new(2, 460, ui_kit::SECTION_GAP);
    columns.set_lead_width(340);
    columns.set_stretch(false);
    columns.append(&preview_card);
    columns.append(&form);
    content.append(&columns);

    let controls = Rc::new(Controls {
        mode,
        theme,
        media,
        background,
        text,
        accent,
        secondary,
        font,
        font_scale,
        brightness,
        rotation,
        refresh,
        unit,
        clock_24,
        gauge,
        overlay,
        metrics,
        widgets,
    });
    let sections = Rc::new(Sections {
        theme_field,
        theme_hint,
        media_field,
        overlay_row,
        appearance: appearance_card,
        metrics_card,
        custom_card,
    });
    let theme_ids = Rc::new(theme_ids);
    let theme_descriptions = Rc::new(theme_descriptions);

    // Show only what the chosen mode and theme use.
    let sync_sections: Rc<dyn Fn()> = {
        let controls = Rc::clone(&controls);
        let sections = Rc::clone(&sections);
        let theme_ids = Rc::clone(&theme_ids);
        let theme_descriptions = Rc::clone(&theme_descriptions);
        let brightness_value = brightness_value.clone();
        let font_scale_value = font_scale_value.clone();
        Rc::new(move || {
            let mode = controls.mode.selected();
            let theme_index = controls.theme.selected() as usize;
            let theme_id = theme_ids.get(theme_index).map(String::as_str).unwrap_or("");
            let is_theme = mode == 0;
            let is_media = mode == 1 || mode == 2;
            sections.theme_field.set_visible(is_theme);
            sections.media_field.set_visible(is_media);
            sections.overlay_row.set_visible(is_media);
            sections.appearance.set_visible(mode != 3);
            sections.metrics_card.set_visible(is_theme && theme_id == "multi-metric");
            sections.custom_card.set_visible(is_theme && theme_id == "custom");
            let description = theme_descriptions
                .get(theme_index)
                .cloned()
                .unwrap_or_default();
            sections.theme_hint.set_visible(!description.is_empty());
            sections.theme_hint.set_text(&description);
            brightness_value.set_text(&format!("{:.0}%", controls.brightness.value()));
            font_scale_value.set_text(&format!("{:.0}%", controls.font_scale.value() * 100.0));
        })
    };
    sync_sections();

    // -------------------------------------------------------------- preview
    let preview_generation = Rc::new(Cell::new(0u64));
    let refresh_preview: Rc<dyn Fn()> = {
        let picture = picture.clone();
        let preview_message = preview_message.clone();
        let controls = Rc::clone(&controls);
        let theme_ids = Rc::clone(&theme_ids);
        let generation = Rc::clone(&preview_generation);
        Rc::new(move || {
            let settings = match build_settings(&controls, theme_ids.as_slice(), false) {
                Ok(settings) => settings,
                Err(error) => {
                    show_error(&preview_message, error);
                    return;
                }
            };
            let current = generation.get().wrapping_add(1);
            generation.set(current);
            let picture = picture.clone();
            let preview_message = preview_message.clone();
            let generation = Rc::clone(&generation);
            client::run_async(
                move || client::preview_draft(&settings),
                move |result| {
                    if generation.get() != current {
                        return;
                    }
                    match result {
                        Ok(png) => {
                            match gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from(&png[..])) {
                                Ok(texture) => {
                                    picture.set_paintable(Some(&texture));
                                    show_info(&preview_message, "");
                                }
                                Err(error) => show_error(
                                    &preview_message,
                                    format!("Could not decode the preview: {error}"),
                                ),
                            }
                        }
                        Err(error) => show_error(
                            &preview_message,
                            format!("Preview unavailable: {error}"),
                        ),
                    }
                },
            );
        })
    };
    // Debounce live edits so dragging a slider does not flood the service.
    let schedule_preview: Rc<dyn Fn()> = {
        let refresh_preview = Rc::clone(&refresh_preview);
        let sync_sections = Rc::clone(&sync_sections);
        let pending = Rc::new(Cell::new(false));
        Rc::new(move || {
            sync_sections();
            if pending.replace(true) {
                return;
            }
            let pending = Rc::clone(&pending);
            let refresh_preview = Rc::clone(&refresh_preview);
            gtk::glib::timeout_add_local_once(Duration::from_millis(180), move || {
                pending.set(false);
                refresh_preview();
            });
        })
    };

    {
        let refresh_preview = refresh_preview.clone();
        picture.connect_map(move |_| refresh_preview());
    }
    {
        let refresh_preview = refresh_preview.clone();
        let picture = picture.clone();
        gtk::glib::timeout_add_seconds_local(5, move || {
            if picture.is_mapped() {
                refresh_preview();
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    // -------------------------------------------------------------- actions
    {
        let controls = Rc::clone(&controls);
        let theme_ids = Rc::clone(&theme_ids);
        let message = preview_message.clone();
        let refresh_preview = refresh_preview.clone();
        save.connect_clicked(move |button| match build_settings(&controls, theme_ids.as_slice(), true) {
            Ok(settings) => {
                show_info(&message, "");
                button.set_sensitive(false);
                ui_kit::toast("Saving and sending to the LCD…", Tone::Info);
                let button = button.clone();
                let refresh_preview = Rc::clone(&refresh_preview);
                client::run_async(
                    move || {
                        let saved = client::set_lcd(settings)?;
                        let pushed = client::push_lcd();
                        Ok::<_, String>((saved, pushed))
                    },
                    move |result| {
                        button.set_sensitive(true);
                        refresh_preview();
                        match result {
                            Ok((saved, Ok(_))) => ui_kit::toast(
                                &format!("{saved} Sent to the panel."),
                                Tone::Success,
                            ),
                            Ok((saved, Err(error))) => ui_kit::toast(
                                &format!("{saved} Sending failed: {error}"),
                                Tone::Error,
                            ),
                            Err(error) => ui_kit::toast(&error, Tone::Error),
                        }
                    },
                );
            }
            Err(error) => show_error(&message, error),
        });
    }
    {
        let refresh_preview = refresh_preview.clone();
        preview_refresh.connect_clicked(move |_| refresh_preview());
    }
    {
        let controls = Rc::clone(&controls);
        let schedule_preview = Rc::clone(&schedule_preview);
        upload.connect_clicked(move |_| {
            let schedule_for_dialog = Rc::clone(&schedule_preview);
            let dialog = gtk::FileDialog::new();
            dialog.set_title("Choose an image or animation");
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Images and animations"));
            for mime in ["image/png", "image/jpeg", "image/bmp", "image/gif", "image/webp"] {
                filter.add_mime_type(mime);
            }
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            dialog.set_filters(Some(&filters));
            let controls = Rc::clone(&controls);
            dialog.open(
                ui_kit::active_window().as_ref(),
                None::<&gtk::gio::Cancellable>,
                move |result| {
                    let Ok(file) = result else {
                        return;
                    };
                    let Some(path) = file.path() else {
                        ui_kit::toast("The selected file has no local path.", Tone::Error);
                        return;
                    };
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("media")
                        .to_string();
                    let data = match std::fs::read(&path) {
                        Ok(data) => data,
                        Err(error) => {
                            ui_kit::toast(&format!("Could not read the file: {error}"), Tone::Error);
                            return;
                        }
                    };
                    match client::media_upload(&name, &data) {
                        Ok(media) => {
                            let mut names = vec!["(none)".to_string()];
                            names.extend(media.files.iter().cloned());
                            controls.media.set_model(Some(&StringList::new(
                                &names.iter().map(String::as_str).collect::<Vec<_>>(),
                            )));
                            if let Some(stored) = &media.stored {
                                if let Some(index) = names.iter().position(|name| name == stored) {
                                    controls.media.set_selected(index as u32);
                                }
                            }
                            schedule_for_dialog();
                            ui_kit::toast(
                                "Uploaded. Save to show it on the LCD.",
                                Tone::Success,
                            );
                        }
                        Err(error) => ui_kit::toast(&error, Tone::Error),
                    }
                },
            );
        });
    }
    // Every control updates the draft preview.
    for dropdown in [
        &controls.mode,
        &controls.theme,
        &controls.media,
        &controls.rotation,
        &controls.unit,
        &controls.gauge,
    ] {
        let schedule_preview = Rc::clone(&schedule_preview);
        dropdown.connect_selected_notify(move |_| schedule_preview());
    }
    for scale in [&controls.brightness, &controls.font_scale] {
        let schedule_preview = Rc::clone(&schedule_preview);
        scale.connect_value_changed(move |_| schedule_preview());
    }
    for control in [&controls.clock_24, &controls.overlay] {
        let schedule_preview = Rc::clone(&schedule_preview);
        control.connect_active_notify(move |_| schedule_preview());
    }
    for field in [
        &controls.background,
        &controls.text,
        &controls.accent,
        &controls.secondary,
    ] {
        let schedule_preview = Rc::clone(&schedule_preview);
        field.entry.connect_changed(move |_| schedule_preview());
    }
    {
        let schedule_preview = Rc::clone(&schedule_preview);
        controls.font.connect_changed(move |_| schedule_preview());
    }
    {
        let schedule_preview = Rc::clone(&schedule_preview);
        controls.refresh.connect_value_changed(move |_| schedule_preview());
    }
    for check in &controls.metrics {
        let schedule_preview = Rc::clone(&schedule_preview);
        check.connect_toggled(move |_| schedule_preview());
    }
    {
        let schedule_preview = Rc::clone(&schedule_preview);
        controls.widgets.buffer().connect_changed(move |_| schedule_preview());
    }

    scroller.upcast()
}

fn build_settings(
    controls: &Controls,
    theme_ids: &[String],
    validate: bool,
) -> Result<LcdSettings, String> {
    let buffer = controls.widgets.buffer();
    let widgets_text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    let widgets: Vec<LcdWidget> = serde_json::from_str(widgets_text.as_str())
        .map_err(|error| format!("Custom layout JSON: {error}"))?;
    let metrics = controls
        .metrics
        .iter()
        .zip(mylianpc_core::metrics::ALL.iter())
        .filter(|(check, _)| check.is_active())
        .map(|(_, info)| info.key.to_string())
        .collect();
    let media_file = if controls.media.selected() == 0 {
        None
    } else {
        controls
            .media
            .selected_item()
            .and_then(|item| item.downcast::<gtk::StringObject>().ok())
            .map(|item| item.string().to_string())
    };
    let settings = LcdSettings {
        mode: match controls.mode.selected() {
            1 => LcdMode::Image,
            2 => LcdMode::Animation,
            3 => LcdMode::Off,
            _ => LcdMode::Theme,
        },
        theme_id: theme_ids
            .get(controls.theme.selected() as usize)
            .cloned()
            .unwrap_or_else(|| "minimal-temps".to_string()),
        background: controls.background.color().ok_or("Invalid background colour.")?,
        text_color: controls.text.color().ok_or("Invalid text colour.")?,
        accent: controls.accent.color().ok_or("Invalid accent colour.")?,
        secondary: controls.secondary.color().ok_or("Invalid secondary colour.")?,
        font_family: controls.font.text().to_string(),
        font_scale: controls.font_scale.value(),
        unit: if controls.unit.selected() == 1 {
            TemperatureUnit::Fahrenheit
        } else {
            TemperatureUnit::Celsius
        },
        clock_24_hour: controls.clock_24.is_active(),
        gauge_style: match controls.gauge.selected() {
            1 => GaugeStyle::Ring,
            2 => GaugeStyle::Bar,
            _ => GaugeStyle::Arc,
        },
        metrics,
        widgets,
        media_file,
        media_overlay: controls.overlay.is_active(),
        brightness: controls.brightness.value().round() as i32,
        rotation_degrees: [0, 90, 180, 270][controls.rotation.selected().min(3) as usize],
        refresh_milliseconds: controls.refresh.value().round() as u64,
    };
    if validate {
        let problems = settings.validate();
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
    }
    Ok(settings)
}
