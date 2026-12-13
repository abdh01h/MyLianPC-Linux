//! Per-zone lighting editor with a live, animated LED preview, effect
//! toggles, native colour pickers and an explicit colour count (one colour by
//! default, add more when the effect can use them).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, DropDown, Label, Orientation, Scale, StringList, ToggleButton};

use mylianpc_core::color::RgbColor;
use mylianpc_core::device::ZoneInfo;
use mylianpc_core::effect::{LightingEffect, ZoneLighting};
use mylianpc_core::profile::LightingSettings;

use crate::client;
use crate::ui_kit::{self, format_effect, label, page, ColorField, LedPreview, Tone, WrapBox};

const MAX_FIELDS: usize = 6;

const QUICK_COLOURS: [(&str, &str); 8] = [
    ("White", "#FFFFFF"),
    ("Warm white", "#FFB06A"),
    ("Red", "#FF2A3C"),
    ("Orange", "#FF7A00"),
    ("Green", "#2ECC71"),
    ("Teal", "#00E0B0"),
    ("Blue", "#2F6BFF"),
    ("Violet", "#8A4CFF"),
];

fn effect_uses_colours(effect: LightingEffect) -> bool {
    !matches!(
        effect,
        LightingEffect::Off | LightingEffect::Rainbow | LightingEffect::RainbowWave
    )
}

/// Static uses only the first colour; the animated effects can use several.
fn effect_allows_multiple(effect: LightingEffect) -> bool {
    matches!(
        effect,
        LightingEffect::Breathing
            | LightingEffect::Flash
            | LightingEffect::ColorCycle
            | LightingEffect::Wave
            | LightingEffect::Gradient
    )
}

/// Speed only changes effects that move.
fn effect_is_animated(effect: LightingEffect) -> bool {
    !matches!(
        effect,
        LightingEffect::Off | LightingEffect::Static | LightingEffect::Gradient
    )
}

/// Trailing repeated colours add nothing to a gradient or wave; trimming them
/// stops the old always-six-fields UI from accumulating duplicates in profiles.
fn effective_colour_count(colors: &[RgbColor]) -> usize {
    let mut count = colors.len().max(1);
    while count > 1 && colors[count - 1] == colors[count - 2] {
        count -= 1;
    }
    count
}

struct State {
    zones: Vec<ZoneInfo>,
    lighting: LightingSettings,
}

struct ColourControls {
    fields: Vec<ColorField>,
    rows: Vec<GtkBox>,
    editor: GtkBox,
    count_row: GtkBox,
    add: Button,
    remove: Button,
    count: Label,
    single_hint: Label,
    no_colour_notice: GtkBox,
    quick_hint: Label,
    swatches: Vec<(Button, RgbColor)>,
    visible: Cell<usize>,
    active: Cell<usize>,
}

impl ColourControls {
    fn new() -> Self {
        let fields: Vec<ColorField> = (0..MAX_FIELDS)
            .map(|_| ColorField::new(RgbColor::WHITE))
            .collect();
        let editor = GtkBox::new(Orientation::Vertical, 14);
        let list = GtkBox::new(Orientation::Vertical, 8);
        let mut rows = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            let row = GtkBox::new(Orientation::Horizontal, 10);
            let name = label(&format!("Colour {}", index + 1), "field-label");
            name.set_width_chars(9);
            row.append(&name);
            row.append(&field.row());
            list.append(&row);
            rows.push(row);
        }
        editor.append(&list);

        let count_row = GtkBox::new(Orientation::Horizontal, 6);
        let add = ui_kit::icon_label_button("mylianpc-add-symbolic", "Add colour", "btn-secondary");
        let remove =
            ui_kit::icon_label_button("mylianpc-remove-symbolic", "Remove last", "btn-ghost");
        let count = label("", "field-hint");
        count_row.append(&add);
        count_row.append(&remove);
        count_row.append(&ui_kit::spacer());
        count_row.append(&count);
        editor.append(&count_row);
        let single_hint = ui_kit::wrapped(
            "This effect uses one colour. Breathing, flash, colour cycle, wave and gradient can blend several.",
            "field-hint",
        );
        editor.append(&single_hint);

        let quick = GtkBox::new(Orientation::Vertical, 8);
        quick.append(&ui_kit::separator());
        let quick_hint = label("Quick colours", "field-label");
        quick.append(&quick_hint);
        let palette = WrapBox::new(6, 6);
        let mut swatches = Vec::new();
        let quick_colours = QUICK_COLOURS
            .iter()
            .map(|(name, hex)| (*name, RgbColor::try_parse_hex(hex).unwrap_or(RgbColor::WHITE)))
            .chain([("Off (black)", RgbColor::BLACK)]);
        for (name, color) in quick_colours {
            let button = ui_kit::swatch_button(name, color);
            palette.append(&button);
            swatches.push((button, color));
        }
        quick.append(&palette);
        editor.append(&quick);

        let no_colour_notice = ui_kit::notice(
            "info",
            "This effect generates its own colours, so there is nothing to pick.",
        );

        let controls = Self {
            fields,
            rows,
            editor,
            count_row,
            add,
            remove,
            count,
            single_hint,
            no_colour_notice,
            quick_hint,
            swatches,
            visible: Cell::new(1),
            active: Cell::new(0),
        };
        controls.set_count(1, MAX_FIELDS);
        controls
    }

    fn set_count(&self, count: usize, max: usize) {
        let count = count.clamp(1, max.clamp(1, MAX_FIELDS));
        self.visible.set(count);
        for (index, row) in self.rows.iter().enumerate() {
            row.set_visible(index < count);
        }
        if self.active.get() >= count {
            self.set_active(count - 1);
        }
    }

    fn set_active(&self, index: usize) {
        self.active.set(index);
        self.quick_hint.set_text(&if self.visible.get() > 1 {
            format!("Quick colours · applied to colour {}", index + 1)
        } else {
            "Quick colours".to_string()
        });
    }

    fn sync(&self, effect: LightingEffect, max_colors: usize) {
        let uses = effect_uses_colours(effect);
        let multiple = effect_allows_multiple(effect) && max_colors > 1;
        self.editor.set_visible(uses);
        self.no_colour_notice.set_visible(!uses);
        self.count_row.set_visible(multiple);
        self.single_hint.set_visible(uses && !multiple);
        let visible = self.visible.get();
        self.add.set_sensitive(visible < max_colors.min(MAX_FIELDS));
        self.remove.set_sensitive(visible > 1);
        self.count
            .set_text(&format!("{visible} of {} colours", max_colors.min(MAX_FIELDS)));
        self.set_active(self.active.get().min(visible.saturating_sub(1)));
    }
}

struct Lighting {
    state: RefCell<State>,
    zone: DropDown,
    zone_hint: Label,
    effects: WrapBox,
    effect_buttons: RefCell<Vec<(LightingEffect, ToggleButton)>>,
    effect: Cell<LightingEffect>,
    colours: ColourControls,
    brightness: Scale,
    brightness_value: Label,
    brightness_field: GtkBox,
    speed: Scale,
    speed_value: Label,
    speed_field: GtkBox,
    preview: LedPreview,
    loading: Cell<bool>,
    actions: Vec<Button>,
}

impl Lighting {
    fn selected_zone(&self) -> Option<ZoneInfo> {
        self.state
            .borrow()
            .zones
            .get(self.zone.selected() as usize)
            .cloned()
    }

    fn set_zone_names(&self) {
        let names: Vec<String> = self
            .state
            .borrow()
            .zones
            .iter()
            .map(|zone| format!("{} · {} LEDs", zone.name, zone.led_count))
            .collect();
        self.zone.set_model(Some(&StringList::new(
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
        )));
    }

    fn read_controls(&self) -> ZoneLighting {
        let effect = self.effect.get();
        let count = if effect_allows_multiple(effect) {
            self.colours.visible.get()
        } else {
            1
        };
        let mut selected: Vec<RgbColor> = self
            .colours
            .fields
            .iter()
            .take(count)
            .filter_map(ColorField::color)
            .collect();
        if selected.is_empty() {
            selected.push(RgbColor::WHITE);
        }
        while selected.len() > 1 && selected[selected.len() - 1] == selected[selected.len() - 2] {
            selected.pop();
        }
        ZoneLighting {
            effect,
            colors: selected,
            brightness: self.brightness.value().round() as i32,
            speed: self.speed.value().round() as i32,
        }
    }

    fn refresh_preview(&self) {
        if self.loading.get() {
            return;
        }
        let Some(zone) = self.selected_zone() else {
            return;
        };
        self.preview
            .update(self.read_controls(), zone.led_count, &zone.name);
    }

    /// Shows the controls that matter for the chosen effect.
    fn sync_effect(&self) {
        let Some(zone) = self.selected_zone() else {
            return;
        };
        let effect = self.effect.get();
        if !effect_allows_multiple(effect) {
            self.colours.set_count(1, zone.max_colors);
        }
        self.colours.sync(effect, zone.max_colors);
        self.brightness_field
            .set_visible(effect != LightingEffect::Off);
        self.speed_field
            .set_visible(zone.has_speed && effect_is_animated(effect));
    }

    fn set_effects(self: &Rc<Self>, effects: &[LightingEffect], selected: LightingEffect) {
        self.effects.remove_all();
        let mut buttons = Vec::new();
        let mut group: Option<ToggleButton> = None;
        for effect in effects {
            let button = ToggleButton::with_label(format_effect(*effect));
            button.add_css_class("segment");
            if let Some(first) = &group {
                button.set_group(Some(first));
            } else {
                group = Some(button.clone());
            }
            self.effects.append(&button);
            buttons.push((*effect, button));
        }
        let selected = if effects.contains(&selected) {
            selected
        } else {
            effects.first().copied().unwrap_or(LightingEffect::Static)
        };
        self.effect.set(selected);
        for (effect, button) in &buttons {
            button.set_active(*effect == selected);
            let this = Rc::clone(self);
            let effect = *effect;
            button.connect_toggled(move |button| {
                if button.is_active() && this.effect.get() != effect {
                    this.effect.set(effect);
                    this.sync_effect();
                    this.refresh_preview();
                }
            });
        }
        *self.effect_buttons.borrow_mut() = buttons;
    }

    fn load_zone(self: &Rc<Self>, index: usize) {
        let Some((zone, requested)) = ({
            let state = self.state.borrow();
            state.zones.get(index).cloned().map(|zone| {
                let requested = state
                    .lighting
                    .for_zone(&zone.id)
                    .cloned()
                    .unwrap_or_default();
                (zone, requested)
            })
        }) else {
            return;
        };
        self.loading.set(true);
        self.set_effects(&zone.effects, requested.effect);

        let mut count = effective_colour_count(&requested.colors);
        if !effect_allows_multiple(requested.effect) {
            count = 1;
        }
        self.colours
            .set_count(count.min(zone.max_colors).max(1), zone.max_colors);
        for (index, field) in self.colours.fields.iter().enumerate() {
            let colour = requested
                .colors
                .get(index)
                .copied()
                .or_else(|| requested.colors.first().copied())
                .unwrap_or(RgbColor::WHITE);
            field.set_color(colour);
        }
        self.colours.set_active(0);
        self.brightness
            .set_value(requested.brightness.clamp(0, 100) as f64);
        self.speed.set_value(requested.speed.clamp(0, 100) as f64);
        self.brightness_value
            .set_text(&format!("{}%", requested.brightness.clamp(0, 100)));
        self.speed_value
            .set_text(&format!("{}%", requested.speed.clamp(0, 100)));
        self.zone_hint.set_text(&format!(
            "{} LEDs · up to {} colour{}.{}",
            zone.led_count,
            zone.max_colors,
            if zone.max_colors == 1 { "" } else { "s" },
            zone.note
                .as_deref()
                .map(|note| format!(" {note}"))
                .unwrap_or_default()
        ));
        self.sync_effect();
        self.loading.set(false);
        self.refresh_preview();
    }

    fn set_busy(&self, busy: bool) {
        for button in &self.actions {
            button.set_sensitive(!busy);
        }
    }

    /// Runs a hardware write on a worker thread and reports through a toast.
    fn run(self: &Rc<Self>, start: &str, work: impl FnOnce() -> Result<String, String> + Send + 'static) {
        self.set_busy(true);
        ui_kit::toast(start, Tone::Info);
        let this = Rc::clone(self);
        client::run_async(work, move |result| {
            this.set_busy(false);
            if result.is_ok() {
                // Keep the in-memory copy in step with what the service now holds.
                if let Ok(lighting) = client::lighting() {
                    this.state.borrow_mut().lighting = lighting;
                }
            }
            ui_kit::toast_result(&result);
        });
    }
}

pub fn build() -> gtk::Widget {
    let (scroller, content) = page(
        "Lighting",
        "Pick a zone, an effect and colours. The preview animates with the same code that drives the LEDs.",
    );

    let (zones, lighting) = match (client::zones(), client::lighting()) {
        (Ok(zones), Ok(lighting)) => (zones, lighting),
        (Err(error), _) | (_, Err(error)) => {
            content.append(&ui_kit::unavailable("Lighting is unavailable", &error));
            return scroller.upcast();
        }
    };
    if zones.is_empty() {
        content.append(&ui_kit::unavailable(
            "No lighting zones",
            "No lighting zones are advertised by the connected adapters.",
        ));
        return scroller.upcast();
    }

    // ------------------------------------------------------------ preview
    let (preview, preview_box) = LedPreview::new();
    let (preview_card, preview_body, _) = ui_kit::card_with_header("Preview", None);
    preview_body.append(&preview_box);
    content.append(&preview_card);

    // --------------------------------------------------- zone and effect
    let (zone_card, zone_body, _) = ui_kit::card_with_header("Zone and effect", None);
    let zone = DropDown::from_strings(&[] as &[&str]);
    zone.set_hexpand(true);
    let zone_hint = ui_kit::wrapped("", "field-hint");
    let zone_field = ui_kit::field("Zone", &zone);
    zone_field.append(&zone_hint);
    zone_body.append(&zone_field);

    let effects = WrapBox::new(6, 6);
    zone_body.append(&ui_kit::field("Effect", &effects));

    let brightness = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
    let brightness_value = label("100%", "");
    let brightness_field = ui_kit::slider_field("Brightness", &brightness, &brightness_value);
    let speed = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
    let speed_value = label("50%", "");
    let speed_field = ui_kit::slider_field("Speed", &speed, &speed_value);
    zone_body.append(&brightness_field);
    zone_body.append(&speed_field);

    // ------------------------------------------------------------ colours
    let colours = ColourControls::new();
    let (colour_card, colour_body, _) = ui_kit::card_with_header("Colours", None);
    colour_body.append(&colours.editor);
    colour_body.append(&colours.no_colour_notice);

    let columns = ui_kit::adaptive_columns(780);
    zone_card.set_hexpand(true);
    colour_card.set_hexpand(true);
    zone_card.set_valign(gtk::Align::Start);
    colour_card.set_valign(gtk::Align::Start);
    columns.append(&zone_card);
    columns.append(&colour_card);
    content.append(&columns);

    // ------------------------------------------------------------ actions
    let action_card = GtkBox::new(Orientation::Horizontal, 12);
    action_card.add_css_class("card");
    let left = ui_kit::toolbar();
    let reload = ui_kit::icon_label_button("mylianpc-refresh-symbolic", "Reload", "btn-ghost");
    reload.set_tooltip_text(Some("Discard unsaved edits and load what the service holds"));
    let reset = ui_kit::icon_label_button("mylianpc-power-symbolic", "All zones off", "btn-danger");
    left.append(&reload);
    left.append(&reset);
    let right = ui_kit::action_bar();
    right.set_hexpand(true);
    let off = ui_kit::secondary_button("Turn zone off");
    let apply = ui_kit::secondary_button("Apply to zone");
    let all = ui_kit::primary_button("Apply to every zone");
    right.append(&off);
    right.append(&apply);
    right.append(&all);
    action_card.append(&left);
    action_card.append(&right);
    content.append(&action_card);

    let page_state = Rc::new(Lighting {
        state: RefCell::new(State { zones, lighting }),
        zone,
        zone_hint,
        effects,
        effect_buttons: RefCell::new(Vec::new()),
        effect: Cell::new(LightingEffect::Static),
        colours,
        brightness,
        brightness_value,
        brightness_field,
        speed,
        speed_value,
        speed_field,
        preview,
        loading: Cell::new(false),
        actions: vec![off.clone(), apply.clone(), all.clone(), reset.clone(), reload.clone()],
    });
    page_state.set_zone_names();
    page_state.zone.set_selected(0);
    page_state.load_zone(0);

    // --------------------------------------------------------------- wiring
    {
        let this = Rc::clone(&page_state);
        page_state
            .zone
            .connect_selected_notify(move |dropdown| this.load_zone(dropdown.selected() as usize));
    }
    {
        let this = Rc::clone(&page_state);
        page_state.colours.add.connect_clicked(move |_| {
            let Some(zone) = this.selected_zone() else {
                return;
            };
            let visible = this.colours.visible.get();
            if visible >= zone.max_colors.min(MAX_FIELDS) {
                return;
            }
            if let Some(previous) = this.colours.fields[visible - 1].color() {
                this.colours.fields[visible].set_color(previous);
            }
            this.colours.set_count(visible + 1, zone.max_colors);
            this.colours.set_active(visible);
            this.colours.sync(this.effect.get(), zone.max_colors);
            this.refresh_preview();
        });
    }
    {
        let this = Rc::clone(&page_state);
        page_state.colours.remove.connect_clicked(move |_| {
            let Some(zone) = this.selected_zone() else {
                return;
            };
            let visible = this.colours.visible.get();
            if visible <= 1 {
                return;
            }
            this.colours.set_count(visible - 1, zone.max_colors);
            this.colours.sync(this.effect.get(), zone.max_colors);
            this.refresh_preview();
        });
    }
    for (index, field) in page_state.colours.fields.iter().enumerate() {
        let this = Rc::clone(&page_state);
        field.entry.connect_changed(move |_| this.refresh_preview());
        let focus = gtk::EventControllerFocus::new();
        let this = Rc::clone(&page_state);
        focus.connect_enter(move |_| this.colours.set_active(index));
        field.entry.add_controller(focus);
        let this = Rc::clone(&page_state);
        field
            .button
            .connect_clicked(move |_| this.colours.set_active(index));
    }
    // Quick colours set the colour field that was used last.
    for (button, color) in &page_state.colours.swatches {
        let this = Rc::clone(&page_state);
        let color = *color;
        button.connect_clicked(move |_| {
            let index = this.colours.active.get();
            if let Some(field) = this.colours.fields.get(index) {
                field.set_color(color);
            }
        });
    }
    {
        let this = Rc::clone(&page_state);
        page_state.brightness.connect_value_changed(move |scale| {
            this.brightness_value
                .set_text(&format!("{:.0}%", scale.value()));
            this.refresh_preview();
        });
    }
    {
        let this = Rc::clone(&page_state);
        page_state.speed.connect_value_changed(move |scale| {
            this.speed_value.set_text(&format!("{:.0}%", scale.value()));
            this.refresh_preview();
        });
    }
    {
        let this = Rc::clone(&page_state);
        apply.connect_clicked(move |_| {
            let Some(zone) = this.selected_zone() else {
                ui_kit::toast("Choose a zone first.", Tone::Error);
                return;
            };
            let lighting = this.read_controls();
            let zone_id = zone.id.clone();
            this.run(&format!("Applying to {}…", zone.name), move || {
                client::apply_zone(&zone_id, lighting)
            });
        });
    }
    {
        let this = Rc::clone(&page_state);
        all.connect_clicked(move |_| {
            let lighting = this.read_controls();
            this.run("Applying to every zone…", move || {
                client::apply_all(LightingSettings {
                    sync_all: Some(lighting),
                    zones: Default::default(),
                })
            });
        });
    }
    {
        let this = Rc::clone(&page_state);
        off.connect_clicked(move |_| {
            let Some(zone) = this.selected_zone() else {
                ui_kit::toast("Choose a zone first.", Tone::Error);
                return;
            };
            let lighting = ZoneLighting {
                effect: LightingEffect::Off,
                colors: vec![RgbColor::BLACK],
                brightness: 0,
                speed: this.speed.value().round() as i32,
            };
            let zone_id = zone.id.clone();
            this.run(&format!("Turning {} off…", zone.name), move || {
                client::apply_zone(&zone_id, lighting)
            });
        });
    }
    {
        let this = Rc::clone(&page_state);
        reset.connect_clicked(move |_| {
            let this = Rc::clone(&this);
            ui_kit::confirm(
                "Turn every lighting zone off?",
                "This applies Off to the motherboard headers, both memory modules and the pump ring.",
                "Turn off",
                true,
                move || this.run("Turning every zone off…", client::reset_lighting),
            );
        });
    }
    {
        let this = Rc::clone(&page_state);
        reload.connect_clicked(move |_| {
            let this = Rc::clone(&this);
            this.set_busy(true);
            client::run_async(
                || (client::zones(), client::lighting()),
                move |result| {
                    this.set_busy(false);
                    match result {
                        (Ok(zones), Ok(lighting)) => {
                            let selected = this.zone.selected() as usize;
                            let count = zones.len();
                            {
                                let mut state = this.state.borrow_mut();
                                state.zones = zones;
                                state.lighting = lighting;
                            }
                            this.set_zone_names();
                            let selected = selected.min(count.saturating_sub(1));
                            this.zone.set_selected(selected as u32);
                            this.load_zone(selected);
                            ui_kit::toast("Lighting reloaded from the service.", Tone::Success);
                        }
                        (Err(error), _) | (_, Err(error)) => ui_kit::toast(&error, Tone::Error),
                    }
                },
            );
        });
    }

    scroller.upcast()
}
