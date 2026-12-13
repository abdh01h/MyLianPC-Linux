//! Shared hardware profiles with per-row actions and clear active state.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::Utc;
use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Entry, Label, Orientation};
use uuid::Uuid;

use mylianpc_core::profile::{CoolingSettings, HardwareProfile, ProfileDocument};

use crate::client;
use crate::ui_kit::{self, label, page_with_actions, prompt_text, Tone};

struct Profiles {
    document: RefCell<ProfileDocument>,
    list: GtkBox,
    summary: Label,
}

impl Profiles {
    /// Reloads the document from the service and redraws the list.
    fn reload(self: &Rc<Self>) {
        if let Ok(document) = client::profiles() {
            *self.document.borrow_mut() = document;
        }
        rebuild(self);
    }

    /// Runs a profile action and reports it through a toast.
    fn act(self: &Rc<Self>, result: Result<String, String>) {
        self.reload();
        ui_kit::toast_result(&result);
    }
}

pub fn build() -> gtk::Widget {
    let (scroller, content, header_actions) = page_with_actions(
        "Profiles",
        "One shared list for the whole machine. Activating a profile applies its lighting, LCD layout and cooling curves.",
    );

    let document = match client::profiles() {
        Ok(document) => document,
        Err(error) => {
            content.append(&ui_kit::unavailable("Profiles are unavailable", &error));
            return scroller.upcast();
        }
    };

    let import = ui_kit::icon_label_button("mylianpc-import-symbolic", "Import…", "btn-secondary");
    let export_all =
        ui_kit::icon_label_button("mylianpc-export-symbolic", "Export all…", "btn-secondary");
    header_actions.append(&import);
    header_actions.append(&export_all);

    // ----------------------------------------------------------------- save
    let (save_card, save_body, _) = ui_kit::card_with_header(
        "Save the current settings",
        Some("Captures the active lighting, LCD layout and cooling curves as a new profile."),
    );
    let save_row = GtkBox::new(Orientation::Horizontal, 8);
    let name = Entry::new();
    name.set_placeholder_text(Some("Profile name, e.g. Gaming"));
    name.set_hexpand(true);
    let save = ui_kit::icon_label_button("mylianpc-add-symbolic", "Save profile", "btn-primary");
    save_row.append(&name);
    save_row.append(&save);
    save_body.append(&save_row);
    content.append(&save_card);

    // ----------------------------------------------------------------- list
    let (list_card, list_body, list_actions) =
        ui_kit::card_with_header("Saved profiles", None);
    let summary = label("", "card-subtitle");
    let reset = ui_kit::ghost_button("Restore examples");
    reset.set_tooltip_text(Some("Replace the list with the four shipped example profiles"));
    let refresh = ui_kit::icon_button("mylianpc-refresh-symbolic", "Reload the list");
    list_actions.append(&summary);
    list_actions.append(&reset);
    list_actions.append(&refresh);
    let list = GtkBox::new(Orientation::Vertical, 8);
    list_body.append(&list);
    content.append(&list_card);

    let profiles = Rc::new(Profiles {
        document: RefCell::new(document),
        list,
        summary,
    });
    rebuild(&profiles);

    {
        let profiles = Rc::clone(&profiles);
        refresh.connect_clicked(move |_| {
            profiles.reload();
            ui_kit::toast("Profiles reloaded.", Tone::Success);
        });
    }
    {
        let profiles = Rc::clone(&profiles);
        import.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::new();
            dialog.set_title("Import a profile");
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("MyLianPC profiles (JSON)"));
            filter.add_suffix("json");
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            dialog.set_filters(Some(&filters));
            let profiles = Rc::clone(&profiles);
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
                    match std::fs::read_to_string(&path) {
                        Ok(json) => profiles.act(client::import_profile(&json)),
                        Err(error) => ui_kit::toast(
                            &format!("Could not read the file: {error}"),
                            Tone::Error,
                        ),
                    }
                },
            );
        });
    }
    export_all.connect_clicked(move |_| {
        let document = match client::profiles() {
            Ok(document) => document,
            Err(error) => {
                ui_kit::toast(&error, Tone::Error);
                return;
            }
        };
        let json = match serde_json::to_string_pretty(&document) {
            Ok(json) => json,
            Err(error) => {
                ui_kit::toast(&format!("Could not serialize profiles: {error}"), Tone::Error);
                return;
            }
        };
        save_file(
            "Export all profiles",
            &format!("mylianpc-profiles-{}.json", chrono::Local::now().format("%Y-%m-%d")),
            json,
            "All profiles exported to",
        );
    });
    {
        let profiles = Rc::clone(&profiles);
        reset.connect_clicked(move |_| {
            let profiles = Rc::clone(&profiles);
            ui_kit::confirm(
                "Restore the example profiles?",
                "The current profile list is replaced by the four shipped examples. Work becomes active again.",
                "Restore",
                true,
                move || profiles.act(client::reset_profiles()),
            );
        });
    }
    let save_action = {
        let profiles = Rc::clone(&profiles);
        let name = name.clone();
        move || {
            let name_text = name.text().to_string();
            if name_text.trim().is_empty() {
                name.add_css_class("invalid");
                name.grab_focus();
                ui_kit::toast("Enter a name for the new profile.", Tone::Error);
                return;
            }
            name.remove_css_class("invalid");
            let captured = (|| -> Result<HardwareProfile, String> {
                let lighting = client::lighting()?;
                let lcd = client::lcd()?.settings;
                let cooling = client::cooling()?;
                let curves = if cooling.curves.is_empty() {
                    cooling.defaults
                } else {
                    cooling.curves
                };
                Ok(HardwareProfile {
                    id: Uuid::new_v4(),
                    name: name_text.trim().to_string(),
                    lighting: Some(lighting),
                    lcd: Some(lcd),
                    cooling: Some(CoolingSettings { curves }),
                    modified_utc: Utc::now(),
                })
            })();
            match captured {
                Ok(profile) => {
                    let result = client::save_profile(profile);
                    if result.is_ok() {
                        name.set_text("");
                    }
                    profiles.act(result);
                }
                Err(error) => ui_kit::toast(&error, Tone::Error),
            }
        }
    };
    let save_action = Rc::new(save_action);
    {
        let save_action = Rc::clone(&save_action);
        save.connect_clicked(move |_| save_action());
    }
    name.connect_activate(move |_| save_action());

    scroller.upcast()
}

fn save_file(title: &str, initial_name: &str, contents: String, done: &'static str) {
    let dialog = gtk::FileDialog::new();
    dialog.set_title(title);
    dialog.set_initial_name(Some(initial_name));
    dialog.save(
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
            match std::fs::write(&path, contents) {
                Ok(()) => ui_kit::toast(&format!("{done} {}.", path.display()), Tone::Success),
                Err(error) => ui_kit::toast(&format!("Could not write: {error}"), Tone::Error),
            }
        },
    );
}

fn menu_item(text: &str, icon: &str, destructive: bool) -> Button {
    let button = Button::new();
    button.add_css_class("menu-item");
    if destructive {
        button.add_css_class("destructive");
    }
    let content = GtkBox::new(Orientation::Horizontal, 10);
    content.append(&ui_kit::icon(icon, 16));
    content.append(&label(text, ""));
    button.set_child(Some(&content));
    button
}

fn rebuild(profiles: &Rc<Profiles>) {
    while let Some(row) = profiles.list.first_child() {
        profiles.list.remove(&row);
    }
    let document = profiles.document.borrow().clone();
    let active_id = document.active_profile_id;
    let count = document.profiles.len();
    profiles.summary.set_text(&format!(
        "{count} saved",
    ));

    if document.profiles.is_empty() {
        profiles.list.append(&ui_kit::notice(
            "info",
            "No profiles yet. Save the current settings above, or restore the examples.",
        ));
        return;
    }

    // The active profile is listed first.
    let mut ordered = document.profiles.clone();
    ordered.sort_by_key(|profile| Some(profile.id) != active_id);

    for profile in ordered {
        let is_active = Some(profile.id) == active_id;
        let row = GtkBox::new(Orientation::Horizontal, 14);
        row.add_css_class("profile-row");
        if is_active {
            row.add_css_class("active");
        }

        let text = GtkBox::new(Orientation::Vertical, 4);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        let head = GtkBox::new(Orientation::Horizontal, 8);
        let title = label(&profile.name, "row-title");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        head.append(&title);
        if is_active {
            head.append(&ui_kit::pill("Active", "pill-ok"));
        }
        text.append(&head);
        let lcd = profile
            .lcd
            .as_ref()
            .map(|lcd| lcd.theme_id.replace('-', " "))
            .unwrap_or_else(|| "no LCD layout".to_string());
        let curves = profile
            .cooling
            .as_ref()
            .map(|cooling| cooling.curves.len())
            .unwrap_or(0);
        let meta = label(
            &format!(
                "LCD {lcd} · {curves} cooling curve{} · modified {}",
                if curves == 1 { "" } else { "s" },
                profile
                    .modified_utc
                    .with_timezone(&chrono::Local)
                    .format("%-d %b %Y, %H:%M")
            ),
            "row-subtitle",
        );
        meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
        text.append(&meta);
        row.append(&text);

        if !is_active {
            let activate = ui_kit::primary_button("Activate");
            activate.set_valign(gtk::Align::Center);
            let profiles = Rc::clone(profiles);
            let id = profile.id;
            let name = profile.name.clone();
            activate.connect_clicked(move |button| {
                button.set_sensitive(false);
                ui_kit::toast(&format!("Applying {name}…"), Tone::Info);
                let profiles = Rc::clone(&profiles);
                client::run_async(
                    move || client::activate_profile(id),
                    move |outcome| profiles.act(outcome),
                );
            });
            row.append(&activate);
        }

        // Secondary actions live in a menu so each row has one obvious action.
        let more = gtk::MenuButton::new();
        more.set_icon_name("mylianpc-more-symbolic");
        more.add_css_class("btn");
        more.add_css_class("btn-ghost");
        more.add_css_class("btn-icon");
        more.set_valign(gtk::Align::Center);
        more.set_tooltip_text(Some("More actions"));
        let popover = gtk::Popover::new();
        popover.add_css_class("menu-popover");
        popover.set_has_arrow(false);
        popover.set_position(gtk::PositionType::Bottom);
        let menu = GtkBox::new(Orientation::Vertical, 2);
        let rename = menu_item("Rename…", "mylianpc-edit-symbolic", false);
        let duplicate = menu_item("Duplicate…", "mylianpc-copy-symbolic", false);
        let export = menu_item("Export…", "mylianpc-export-symbolic", false);
        let delete = menu_item("Delete", "mylianpc-delete-symbolic", true);
        menu.append(&rename);
        menu.append(&duplicate);
        menu.append(&export);
        menu.append(&ui_kit::separator());
        menu.append(&delete);
        popover.set_child(Some(&menu));
        more.set_popover(Some(&popover));
        row.append(&more);
        profiles.list.append(&row);

        let id = profile.id;
        let name = profile.name.clone();
        {
            let profiles = Rc::clone(profiles);
            let popover = popover.clone();
            let name = name.clone();
            rename.connect_clicked(move |_| {
                popover.popdown();
                let profiles = Rc::clone(&profiles);
                prompt_text("Rename profile", &name, move |new_name| {
                    profiles.act(client::rename_profile(id, new_name.trim()));
                });
            });
        }
        {
            let profiles = Rc::clone(profiles);
            let popover = popover.clone();
            let name = name.clone();
            duplicate.connect_clicked(move |_| {
                popover.popdown();
                let profiles = Rc::clone(&profiles);
                prompt_text("Duplicate profile", &format!("{name} copy"), move |new_name| {
                    profiles.act(client::duplicate_profile(id, new_name.trim()));
                });
            });
        }
        {
            let popover = popover.clone();
            let name = name.clone();
            export.connect_clicked(move |_| {
                popover.popdown();
                match client::export_profile(id) {
                    Ok(json) => save_file(
                        "Export the profile",
                        &format!(
                            "{}.json",
                            name.replace(|c: char| !c.is_alphanumeric() && c != ' ', "")
                                .trim()
                        ),
                        json,
                        "Exported to",
                    ),
                    Err(error) => ui_kit::toast(&error, Tone::Error),
                }
            });
        }
        {
            let profiles = Rc::clone(profiles);
            delete.connect_clicked(move |_| {
                popover.popdown();
                let profiles = Rc::clone(&profiles);
                ui_kit::confirm(
                    &format!("Delete the profile “{name}”?"),
                    "This removes it from the shared list. Other profiles are untouched.",
                    "Delete",
                    true,
                    move || profiles.act(client::delete_profile(id)),
                );
            });
        }
    }
}
