//! MyLianPC GTK4 UI.
//!
//! The window is a thin client: it talks to `mylianpc-service` over the Unix
//! socket and never opens a device node. It follows the system theme through
//! the semantic tokens in `style.css`, and it does not install a client-side
//! titlebar, so the desktop draws the window frame (KDE's Global Theme window
//! decoration, the X11 window manager, or GTK's default decoration).

mod client;
mod icons;
mod pages;
mod ui_kit;
mod widgets;

use std::cell::Cell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, DrawingArea, Image, Label,
    ListBox, ListBoxRow, Orientation, Overlay, SelectionMode, Stack,
};

use ui_kit::Tone;

fn main() -> gtk::glib::ExitCode {
    let page = std::env::var("MYLIANPC_PAGE").ok();
    let app_id = std::env::var("MYLIANPC_APP_ID")
        .unwrap_or_else(|_| "io.github.mylianpc.MyLianPC".to_string());
    let app = Application::builder()
        .application_id(&app_id)
        .build();
    app.connect_activate(move |app| build_ui(app, page.as_deref()));
    app.run()
}

fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        icons::install(&display);
    }
}

const NAV: &[(&str, &str, &str)] = &[
    ("dashboard", "Dashboard", "mylianpc-dashboard-symbolic"),
    ("lighting", "Lighting", "mylianpc-lighting-symbolic"),
    ("lcd", "LCD", "mylianpc-lcd-symbolic"),
    ("profiles", "Profiles", "mylianpc-profiles-symbolic"),
    ("cooling", "Cooling", "mylianpc-cooling-symbolic"),
    ("devices", "Devices", "mylianpc-devices-symbolic"),
    ("settings", "Settings", "mylianpc-settings-symbolic"),
    ("about", "About", "mylianpc-about-symbolic"),
];

/// The bottom-centre notification used for every action result.
struct Toast {
    revealer: gtk::Revealer,
    frame: GtkBox,
    icon: Image,
    label: Label,
    generation: Cell<u64>,
}

impl Toast {
    fn new() -> Rc<Self> {
        let frame = GtkBox::new(Orientation::Horizontal, 10);
        frame.add_css_class("toast");
        let icon = ui_kit::icon("mylianpc-ok-symbolic", 16);
        icon.add_css_class("toast-icon");
        icon.set_valign(gtk::Align::Start);
        let label = Label::new(None);
        label.set_wrap(true);
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.set_max_width_chars(70);
        label.set_xalign(0.0);
        label.add_css_class("toast-text");
        frame.append(&icon);
        frame.append(&label);
        let close = ui_kit::icon_button("window-close-symbolic", "Dismiss");
        close.add_css_class("toast-close");
        close.set_valign(gtk::Align::Start);
        frame.append(&close);
        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        revealer.set_transition_duration(180);
        revealer.set_halign(gtk::Align::Center);
        revealer.set_valign(gtk::Align::End);
        revealer.set_margin_bottom(20);
        revealer.set_margin_start(24);
        revealer.set_margin_end(24);
        revealer.set_child(Some(&frame));
        let toast = Rc::new(Self {
            revealer,
            frame,
            icon,
            label,
            generation: Cell::new(0),
        });
        {
            let revealer = toast.revealer.clone();
            close.connect_clicked(move |_| revealer.set_reveal_child(false));
        }
        toast
    }

    fn show(self: &Rc<Self>, message: &str, tone: Tone) {
        for class in ["toast-info", "toast-success", "toast-error"] {
            self.frame.remove_css_class(class);
        }
        let (class, icon) = match tone {
            Tone::Info => ("toast-info", "mylianpc-info-symbolic"),
            Tone::Success => ("toast-success", "mylianpc-ok-symbolic"),
            Tone::Error => ("toast-error", "mylianpc-error-symbolic"),
        };
        self.frame.add_css_class(class);
        self.icon.set_icon_name(Some(icon));
        self.label.set_text(message.trim());
        self.revealer.set_reveal_child(true);
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        // Errors stay longer: they usually need reading.
        let seconds = match tone {
            Tone::Error => 8,
            _ => 4,
        };
        let toast = Rc::clone(self);
        gtk::glib::timeout_add_seconds_local_once(seconds, move || {
            if toast.generation.get() == generation {
                toast.revealer.set_reveal_child(false);
            }
        });
    }
}

fn draw_logo(context: &gtk::cairo::Context, width: i32, height: i32) {
    let center = width as f64 / 2.0;
    let center_y = height as f64 / 2.0;
    let radius = (width.min(height) as f64 / 2.0) - 1.0;
    context.set_source_rgb(0.03, 0.06, 0.09);
    context.rectangle(0.0, 0.0, width as f64, height as f64);
    let _ = context.fill();
    context.set_line_width(radius * 0.2);
    context.set_source_rgb(0.0, 0.78, 0.61);
    context.arc(center, center_y, radius * 0.62, -2.2, 1.1);
    let _ = context.stroke();
    context.set_source_rgb(0.54, 0.42, 1.0);
    context.arc(center, center_y, radius * 0.62, 1.3, 3.9);
    let _ = context.stroke();
    context.set_source_rgb(0.91, 0.94, 0.97);
    context.arc(center, center_y, radius * 0.22, 0.0, std::f64::consts::TAU);
    let _ = context.fill();
}

/// The brand mark, drawn so it stays crisp at any scale.
pub fn logo(size: i32) -> DrawingArea {
    let logo = DrawingArea::new();
    logo.set_content_width(size);
    logo.set_content_height(size);
    logo.add_css_class("logo");
    logo.set_valign(gtk::Align::Center);
    logo.set_draw_func(|_, context, width, height| draw_logo(context, width, height));
    logo
}

fn build_ui(app: &Application, page: Option<&str>) {
    if let Some(window) = app.windows().first() {
        window.present();
        return;
    }
    // Wayland resolves the window icon from the desktop entry named after the
    // application id; X11 takes it from the default icon name.
    gtk::Window::set_default_icon_name("mylianpc");
    install_css();

    let toast = Toast::new();
    {
        let toast = Rc::clone(&toast);
        ui_kit::set_toaster(move |message, tone| toast.show(message, tone));
    }

    let stack = Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(120);
    stack.set_hexpand(true);
    let page_defs: [(&str, &str, gtk::Widget); 8] = [
        ("dashboard", "Dashboard", pages::dashboard::build()),
        ("lighting", "Lighting", pages::lighting::build()),
        ("lcd", "LCD", pages::lcd::build()),
        ("profiles", "Profiles", pages::profiles::build()),
        ("cooling", "Cooling", pages::cooling::build()),
        ("devices", "Devices", pages::devices::build()),
        ("settings", "Settings", pages::settings::build()),
        ("about", "About", pages::about::build()),
    ];
    for (name, title, widget) in &page_defs {
        if std::env::var_os("MYLIANPC_DEBUG_SIZES").is_some() {
            let (min, natural, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
            eprintln!("page {name}: min width {min}, natural width {natural}");
        }
        stack.add_titled(widget, Some(name), title);
    }

    // ------------------------------------------------------------------ sidebar
    let sidebar = GtkBox::new(Orientation::Vertical, 0);
    sidebar.add_css_class("sidebar");
    sidebar.set_size_request(220, -1);
    // A child that expands (the profile name) must not widen the sidebar.
    sidebar.set_hexpand(false);

    let brand = GtkBox::new(Orientation::Horizontal, 12);
    brand.add_css_class("brand");
    brand.append(&logo(34));
    let brand_text = GtkBox::new(Orientation::Vertical, 1);
    brand_text.set_valign(gtk::Align::Center);
    brand_text.append(&ui_kit::label("MyLianPC", "brand-title"));
    brand_text.append(&ui_kit::label("Hardware control", "brand-subtitle"));
    brand.append(&brand_text);
    sidebar.append(&brand);

    let nav = ListBox::new();
    nav.add_css_class("nav-list");
    nav.set_selection_mode(SelectionMode::Single);
    let mut rows = Vec::new();
    for (index, (name, title, icon)) in NAV.iter().enumerate() {
        let row = ListBoxRow::new();
        let content = GtkBox::new(Orientation::Horizontal, 12);
        content.add_css_class("nav-row");
        let image = ui_kit::icon(icon, 16);
        image.add_css_class("nav-icon");
        content.append(&image);
        content.append(&ui_kit::label(title, "nav-label"));
        row.set_child(Some(&content));
        row.set_tooltip_text(Some(&format!("{title}  (Ctrl+{})", index + 1)));
        nav.append(&row);
        rows.push(((*name).to_string(), row));
    }
    sidebar.append(&nav);

    let spacer = GtkBox::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);

    let footer = GtkBox::new(Orientation::Vertical, 10);
    footer.add_css_class("sidebar-footer");
    let status_card = GtkBox::new(Orientation::Vertical, 8);
    status_card.add_css_class("status-card");
    let status_row = GtkBox::new(Orientation::Horizontal, 8);
    let dot = ui_kit::status_dot("dot-muted");
    let status_text = ui_kit::label("Connecting…", "status-title");
    status_text.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status_row.append(&dot);
    status_row.append(&status_text);
    status_card.append(&status_row);
    let profile_row = GtkBox::new(Orientation::Horizontal, 6);
    profile_row.append(&ui_kit::label("Profile", "status-caption"));
    let profile_text = ui_kit::label("—", "status-value");
    profile_text.set_ellipsize(gtk::pango::EllipsizeMode::End);
    profile_text.set_hexpand(true);
    profile_text.set_xalign(1.0);
    profile_row.append(&profile_text);
    status_card.append(&profile_row);
    status_card.set_tooltip_text(Some(&format!(
        "Service socket: {}",
        mylianpc_core::ipc::socket_path().display()
    )));
    footer.append(&status_card);
    let reapply = ui_kit::icon_label_button(
        "mylianpc-refresh-symbolic",
        "Re-apply profile",
        "btn-secondary",
    );
    reapply.set_tooltip_text(Some(
        "Send the active profile's lighting, LCD and cooling to every device again",
    ));
    reapply.connect_clicked(move |button| {
        button.set_sensitive(false);
        ui_kit::toast("Re-applying the active profile…", Tone::Info);
        let button = button.clone();
        client::run_async(client::reapply, move |result| {
            button.set_sensitive(true);
            ui_kit::toast_result(&result);
        });
    });
    footer.append(&reapply);
    sidebar.append(&footer);
    {
        let busy = Rc::new(Cell::new(false));
        let refresh_footer = {
            let busy = Rc::clone(&busy);
            move || {
                if busy.replace(true) {
                    return;
                }
                let dot = dot.clone();
                let status_text = status_text.clone();
                let profile_text = profile_text.clone();
                let busy = Rc::clone(&busy);
                client::run_async(client::status, move |status| {
                    busy.set(false);
                    match status {
                        Ok(status) => {
                            let connected = status
                                .devices
                                .iter()
                                .filter(|device| {
                                    format!("{:?}", device.state).to_lowercase() == "connected"
                                })
                                .count();
                            let all = connected == status.devices.len();
                            ui_kit::set_dot_kind(&dot, if all { "dot-ok" } else { "dot-warn" });
                            status_text.set_text(&format!(
                                "{connected} of {} devices online",
                                status.devices.len()
                            ));
                            status_text.set_tooltip_text(Some(&format!(
                                "Service {}",
                                status.version
                            )));
                            profile_text.set_text(
                                status.active_profile_name.as_deref().unwrap_or("None"),
                            );
                        }
                        Err(_) => {
                            ui_kit::set_dot_kind(&dot, "dot-error");
                            status_text.set_text("Service unavailable");
                            profile_text.set_text("—");
                        }
                    }
                });
            }
        };
        refresh_footer();
        gtk::glib::timeout_add_seconds_local(2, move || {
            refresh_footer();
            gtk::glib::ControlFlow::Continue
        });
    }

    // --------------------------------------------------------------- content
    let overlay = Overlay::new();
    overlay.set_child(Some(&stack));
    overlay.add_overlay(&toast.revealer);
    overlay.set_hexpand(true);

    let main = GtkBox::new(Orientation::Horizontal, 0);
    main.add_css_class("app-root");
    main.append(&sidebar);
    main.append(&overlay);

    if std::env::var_os("MYLIANPC_DEBUG_SIZES").is_some() {
        let (min, natural, _, _) = main.measure(gtk::Orientation::Horizontal, -1);
        eprintln!("main: min {min}, natural {natural}");
    }
    let window = ApplicationWindow::builder()
        .application(app)
        .title("MyLianPC")
        .default_width(window_size().0)
        .default_height(window_size().1)
        .child(&main)
        .build();
    window.add_css_class("mylianpc");
    window.set_resizable(true);
    set_tone(&window);
    if let Some(settings) = gtk::Settings::default() {
        let window_for_theme = window.clone();
        settings.connect_gtk_theme_name_notify(move |_| {
            let window = window_for_theme.clone();
            gtk::glib::idle_add_local_once(move || set_tone(&window));
        });
        let window_for_dark = window.clone();
        settings.connect_gtk_application_prefer_dark_theme_notify(move |_| {
            let window = window_for_dark.clone();
            gtk::glib::idle_add_local_once(move || set_tone(&window));
        });
    }

    // ------------------------------------------------------------ navigation
    let initial = page
        .filter(|page| NAV.iter().any(|(name, _, _)| name == page))
        .unwrap_or("dashboard");
    if let Some((_, row)) = rows.iter().find(|(name, _)| name == initial) {
        nav.select_row(Some(row));
        stack.set_visible_child_name(initial);
    }
    {
        let stack = stack.clone();
        let rows = rows.clone();
        nav.connect_row_selected(move |_, selected| {
            if let Some(selected) = selected {
                if let Some((name, _)) = rows.iter().find(|(_, row)| row == selected) {
                    stack.set_visible_child_name(name);
                }
            }
        });
    }

    // Ctrl+1 … Ctrl+8 jump between pages. Arrow keys change the focused select
    // (GtkDropDown) directly, whether its popup is open or closed.
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let rows = rows.clone();
        let window_for_keys = window.clone();
        key.connect_key_pressed(move |_, keyval, _code, state| {
            let modifiers = gtk::gdk::ModifierType::CONTROL_MASK
                | gtk::gdk::ModifierType::ALT_MASK
                | gtk::gdk::ModifierType::SUPER_MASK;
            if !state.intersects(modifiers)
                && matches!(keyval, gtk::gdk::Key::Up | gtk::gdk::Key::Down)
            {
                if let Some(dropdown) = focused_dropdown(&window_for_keys) {
                    let delta = if keyval == gtk::gdk::Key::Up { -1 } else { 1 };
                    if step_dropdown(&dropdown, delta) {
                        return gtk::glib::Propagation::Stop;
                    }
                }
            }
            if !state.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                return gtk::glib::Propagation::Proceed;
            }
            let index = match keyval {
                gtk::gdk::Key::_1 => 0,
                gtk::gdk::Key::_2 => 1,
                gtk::gdk::Key::_3 => 2,
                gtk::gdk::Key::_4 => 3,
                gtk::gdk::Key::_5 => 4,
                gtk::gdk::Key::_6 => 5,
                gtk::gdk::Key::_7 => 6,
                gtk::gdk::Key::_8 => 7,
                _ => return gtk::glib::Propagation::Proceed,
            };
            if let Some((_, row)) = rows.get(index) {
                nav.select_row(Some(row));
            }
            gtk::glib::Propagation::Stop
        });
    }
    window.add_controller(key);

    window.present();
    if let Ok(path) = std::env::var("MYLIANPC_SCREENSHOT") {
        schedule_screenshot(&window, path);
    }
    // GTK focuses the first focusable control while mapping, which leaves a
    // bright focus ring on an untouched card. Start with no control focused;
    // Tab and the shortcuts still work normally.
    let window_for_focus = window.clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        gtk::prelude::GtkWindowExt::set_focus(&window_for_focus, None::<&gtk::Widget>);
    });
}

/// Development helper: `MYLIANPC_SCREENSHOT=/path.png` renders the window's
/// own contents to a PNG once the first readings have arrived, then quits.
/// It works on headless backends such as Broadway, so documentation
/// screenshots never need a desktop capture tool.
fn schedule_screenshot(window: &ApplicationWindow, path: String) {
    let delay = std::env::var("MYLIANPC_SCREENSHOT_DELAY_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2500);
    let window = window.clone();
    let attempts = Rc::new(Cell::new(0u32));
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(delay), move || {
        let paintable = gtk::WidgetPaintable::new(window.child().as_ref());
        let (width, height) = (window.width(), window.height());
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, width as f64, height as f64);
        let texture = snapshot.to_node().and_then(|node| {
            window
                .renderer()
                .map(|renderer| renderer.render_texture(&node, None))
        });
        let done = match texture {
            Some(texture) => {
                if let Err(error) = texture.save_to_png(&path) {
                    eprintln!("screenshot: {error}");
                }
                true
            }
            // The first frame may not have been drawn yet; try again.
            None => {
                attempts.set(attempts.get() + 1);
                window.queue_draw();
                attempts.get() > 20
            }
        };
        if done {
            if let Some(app) = window.application() {
                app.quit();
            }
            return gtk::glib::ControlFlow::Break;
        }
        gtk::glib::ControlFlow::Continue
    });
}

fn window_size() -> (i32, i32) {
    std::env::var("MYLIANPC_WINDOW_SIZE")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
        })
        .unwrap_or((1150, 800))
}

fn focused_dropdown(window: &ApplicationWindow) -> Option<gtk::DropDown> {
    let mut widget = gtk::prelude::GtkWindowExt::focus(window)?;
    loop {
        if let Ok(dropdown) = widget.clone().downcast::<gtk::DropDown>() {
            return Some(dropdown);
        }
        widget = widget.parent()?;
    }
}

fn step_dropdown(dropdown: &gtk::DropDown, delta: i32) -> bool {
    let Some(model) = dropdown.model() else {
        return false;
    };
    let count = model.n_items();
    if count == 0 {
        return false;
    }
    let current = dropdown.selected();
    dropdown.set_selected(stepped_selection(current, count, delta));
    true
}

fn stepped_selection(current: u32, count: u32, delta: i32) -> u32 {
    if count == 0 {
        return 0;
    }
    let current = if current >= count { 0 } else { current as i64 };
    (current + delta as i64).rem_euclid(count as i64) as u32
}

fn set_tone(window: &ApplicationWindow) {
    window.remove_css_class("dark-tone");
    window.remove_css_class("light-tone");
    window.add_css_class(if is_dark(window) { "dark-tone" } else { "light-tone" });
}

#[allow(deprecated)]
fn is_dark(window: &ApplicationWindow) -> bool {
    if let Some(color) = window.style_context().lookup_color("theme_bg_color") {
        let luminance =
            0.2126 * color.red() + 0.7152 * color.green() + 0.0722 * color.blue();
        return luminance < 0.5;
    }
    if let Some(settings) = gtk::Settings::default() {
        if settings.is_gtk_application_prefer_dark_theme() {
            return true;
        }
        if let Some(name) = settings.gtk_theme_name() {
            return name.to_lowercase().contains("dark");
        }
    }
    false
}


#[cfg(test)]
mod tests {
    use super::stepped_selection;

    #[test]
    fn arrow_selection_wraps_at_both_ends() {
        assert_eq!(stepped_selection(0, 3, -1), 2);
        assert_eq!(stepped_selection(2, 3, 1), 0);
        assert_eq!(stepped_selection(1, 3, 1), 2);
        assert_eq!(stepped_selection(1, 3, -1), 0);
        assert_eq!(stepped_selection(u32::MAX, 3, 1), 1);
        assert_eq!(stepped_selection(0, 0, 1), 0);
    }
}
