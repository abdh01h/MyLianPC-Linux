//! Live dashboard: the health of the service and the most important readings.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Label, Orientation, ProgressBar};

use mylianpc_core::color::RgbColor;
use mylianpc_core::metrics;
use mylianpc_core::network::NetworkSnapshot;
use mylianpc_hardware::sensors::Snapshot;

use crate::client;
use crate::ui_kit::{self, label, page, LineChart, WrapBox};
use crate::widgets::{percent, rate_text};

const TEAL: RgbColor = RgbColor::new(0x00, 0xC8, 0x9C);
const VIOLET: RgbColor = RgbColor::new(0x8A, 0x6C, 0xFF);
const BLUE: RgbColor = RgbColor::new(0x3B, 0x82, 0xF6);

/// One device or subsystem: a big reading, a bar and a few small statistics.
struct MetricCard {
    device: Label,
    value: Label,
    unit: Label,
    bar_box: GtkBox,
    bar: ProgressBar,
    bar_caption: Label,
    bar_value: Label,
    stats: Vec<Label>,
    footer: GtkBox,
}

impl MetricCard {
    fn new(title: &str, icon: &str, bar_class: Option<&str>, stats: &[&str]) -> (GtkBox, Self) {
        let card = GtkBox::new(Orientation::Vertical, 12);
        card.add_css_class("card");
        card.set_hexpand(true);

        let header = GtkBox::new(Orientation::Vertical, 3);
        let title_row = GtkBox::new(Orientation::Horizontal, 8);
        let image = ui_kit::icon(icon, 16);
        image.add_css_class("metric-icon");
        title_row.append(&image);
        title_row.append(&label(title, "card-title"));
        header.append(&title_row);
        let device = label("", "metric-device");
        device.set_ellipsize(gtk::pango::EllipsizeMode::End);
        header.append(&device);
        card.append(&header);

        let value_row = GtkBox::new(Orientation::Horizontal, 5);
        let value = label("—", "stat-value");
        let unit = label("", "stat-unit");
        unit.set_valign(gtk::Align::End);
        unit.set_margin_bottom(6);
        value_row.append(&value);
        value_row.append(&unit);
        card.append(&value_row);

        let bar_box = GtkBox::new(Orientation::Vertical, 6);
        let bar_head = GtkBox::new(Orientation::Horizontal, 6);
        let bar_caption = label("", "bar-caption");
        let bar_value = label("", "bar-caption");
        bar_head.append(&bar_caption);
        bar_head.append(&ui_kit::spacer());
        bar_head.append(&bar_value);
        let bar = ProgressBar::new();
        bar.set_hexpand(true);
        if let Some(class) = bar_class {
            bar.add_css_class(class);
        }
        bar_box.append(&bar_head);
        bar_box.append(&bar);
        card.append(&bar_box);

        let spring = GtkBox::new(Orientation::Vertical, 0);
        spring.set_vexpand(true);
        card.append(&spring);

        let footer = GtkBox::new(Orientation::Vertical, 8);
        footer.set_visible(false);
        card.append(&footer);

        let (stat_row, stat_values) = ui_kit::stat_row(stats);
        if !stats.is_empty() {
            card.append(&stat_row);
        }
        (
            card,
            Self {
                device,
                value,
                unit,
                bar_box,
                bar,
                bar_caption,
                bar_value,
                stats: stat_values,
                footer,
            },
        )
    }

    fn set_value(&self, value: &str, unit: &str) {
        self.value.set_text(value);
        self.unit.set_text(unit);
    }

    fn set_bar(&self, caption: &str, value: &str, fraction: f64) {
        self.bar_caption.set_text(caption);
        self.bar_value.set_text(value);
        self.bar.set_fraction(fraction.clamp(0.0, 1.0));
    }

    fn set_stat(&self, index: usize, text: &str) {
        if let Some(label) = self.stats.get(index) {
            label.set_text(text);
            label.set_tooltip_text(Some(text));
        }
    }

    /// Colours a temperature reading when it runs hot.
    fn set_heat(&self, temperature: Option<f64>, warm: f64, hot: f64) {
        self.value.remove_css_class("warning-text");
        self.value.remove_css_class("error-text");
        match temperature {
            Some(t) if t >= hot => self.value.add_css_class("error-text"),
            Some(t) if t >= warm => self.value.add_css_class("warning-text"),
            _ => {}
        }
    }
}

struct DriveRow {
    name: Label,
    detail: Label,
    bar: ProgressBar,
}

struct Dashboard {
    headline: Label,
    summary: Label,
    dot: GtkBox,
    devices: WrapBox,
    warnings: GtkBox,
    cpu: MetricCard,
    gpu: MetricCard,
    memory: MetricCard,
    storage: MetricCard,
    drives: RefCell<Vec<DriveRow>>,
    cooler: MetricCard,
    network: MetricCard,
    temperatures: LineChart,
    traffic: LineChart,
}

pub fn build() -> gtk::Widget {
    let (scroller, content) = page(
        "Dashboard",
        "Live readings from every sensor, and the state of each device MyLianPC controls.",
    );

    // ------------------------------------------------------------- status
    let status_card = GtkBox::new(Orientation::Vertical, 12);
    status_card.add_css_class("card");
    let status_row = GtkBox::new(Orientation::Horizontal, 16);
    let status_text = GtkBox::new(Orientation::Horizontal, 12);
    let dot = ui_kit::status_dot("dot-muted");
    status_text.append(&dot);
    let titles = GtkBox::new(Orientation::Vertical, 2);
    let headline = label("Connecting to the service…", "card-title");
    let summary = label("", "card-subtitle");
    summary.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titles.append(&headline);
    titles.append(&summary);
    status_text.append(&titles);
    status_row.append(&status_text);
    let devices = WrapBox::new(8, 8);
    devices.set_hexpand(true);
    devices.set_align_end(true);
    devices.set_valign(gtk::Align::Center);
    status_row.append(&devices);
    status_card.append(&status_row);
    let warnings = GtkBox::new(Orientation::Vertical, 8);
    warnings.set_visible(false);
    status_card.append(&warnings);
    content.append(&status_card);

    // ------------------------------------------------------------ metrics
    let (cpu_card, cpu) =
        MetricCard::new("Processor", "mylianpc-devices-symbolic", None, &["Clock", "Power"]);
    let (gpu_card, gpu) = MetricCard::new(
        "Graphics",
        "mylianpc-gpu-symbolic",
        Some("violet"),
        &["Clock", "Power", "VRAM"],
    );
    let (memory_card, memory) = MetricCard::new(
        "Memory",
        "mylianpc-memory-symbolic",
        Some("blue"),
        &["Speed", "Temp", "EXPO"],
    );
    let (storage_card, storage) =
        MetricCard::new("Storage", "mylianpc-storage-symbolic", None, &[]);
    storage.footer.set_visible(true);
    let (cooler_card, cooler) = MetricCard::new(
        "Liquid cooler",
        "mylianpc-cooling-symbolic",
        None,
        &["Pump", "Fans", "Fan range"],
    );
    cooler.bar_box.set_visible(false);
    let (network_card, network) = MetricCard::new(
        "Network",
        "mylianpc-network-symbolic",
        None,
        &["Upload", "Today ↓", "Today ↑"],
    );
    network.bar_box.set_visible(false);
    let network_footer = ui_kit::wrapped("", "field-hint");
    network.footer.append(&network_footer);
    network.footer.set_visible(true);

    let grid = ui_kit::card_grid(3);
    for card in [&cpu_card, &gpu_card, &memory_card, &cooler_card, &storage_card, &network_card] {
        card.set_size_request(240, -1);
        grid.insert(card, -1);

    }
    content.append(&grid);

    // ------------------------------------------------------------- charts
    let (temperatures, temperature_area) = LineChart::new(
        &[("CPU", TEAL), ("GPU", VIOLET), ("Coolant", BLUE)],
        None,
        |value| format!("{value:.0}°"),
    );
    let (traffic, traffic_area) = LineChart::new(
        &[("Download", BLUE), ("Upload", VIOLET)],
        None,
        |value| rate_text(value).replace(".0 ", " "),
    );
    let (temp_card, temp_body, temp_actions) =
        ui_kit::card_with_header("Temperatures", Some("Last two minutes"));
    temp_actions.append(&temperatures.legend());
    temp_body.append(&temperature_area);
    let (net_card, net_body, net_actions) =
        ui_kit::card_with_header("Network traffic", Some("Last two minutes"));
    net_actions.append(&traffic.legend());
    net_body.append(&traffic_area);
    let charts = ui_kit::card_grid(2);
    temp_card.set_size_request(300, -1);
    net_card.set_size_request(300, -1);
    charts.insert(&temp_card, -1);
    charts.insert(&net_card, -1);
    content.append(&charts);

    let dashboard = Rc::new(Dashboard {
        headline,
        summary,
        dot,
        devices,
        warnings,
        cpu,
        gpu,
        memory,
        storage,
        drives: RefCell::new(Vec::new()),
        cooler,
        network,
        temperatures,
        traffic,
    });
    let network_footer = Rc::new(network_footer);

    let busy = Rc::new(Cell::new(false));
    let start_refresh = {
        let dashboard = Rc::clone(&dashboard);
        let busy = Rc::clone(&busy);
        move || {
            if busy.replace(true) {
                return;
            }
            let dashboard = Rc::clone(&dashboard);
            let network_footer = Rc::clone(&network_footer);
            let busy = Rc::clone(&busy);
            client::run_async(fetch_data, move |data| {
                busy.set(false);
                apply(&dashboard, &network_footer, data);
            });
        }
    };
    start_refresh();
    gtk::glib::timeout_add_seconds_local(1, move || {
        start_refresh();
        gtk::glib::ControlFlow::Continue
    });

    scroller.upcast()
}

fn clear(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

struct DashboardData {
    status: Result<client::ServiceStatus, String>,
    sensors: Result<Snapshot, String>,
    network: Result<NetworkSnapshot, String>,
}

fn fetch_data() -> DashboardData {
    DashboardData {
        status: client::status(),
        sensors: client::sensors(),
        network: client::network(),
    }
}

/// A reading without its unit, or a dash when the sensor is missing.
fn number(snapshot: &Snapshot, key: &str, decimals: usize) -> String {
    snapshot
        .values
        .get(key)
        .map(|value| format!("{value:.decimals$}"))
        .unwrap_or_else(|| "—".to_string())
}

fn with_unit(snapshot: &Snapshot, key: &str, unit: &str, decimals: usize) -> String {
    match snapshot.values.get(key) {
        Some(value) => format!("{value:.decimals$} {unit}"),
        None => "—".to_string(),
    }
}

fn short_device_name(id: &str) -> &str {
    match id {
        "lianli-hydroshift2" => "Cooler",
        "gigabyte-fusion2" => "Motherboard",
        "corsair-dram" => "Memory",
        "sensors" => "Sensors",
        other => other,
    }
}

fn apply(dashboard: &Dashboard, network_footer: &Label, data: DashboardData) {
    apply_status(dashboard, data.status);
    match data.sensors {
        Ok(snapshot) => apply_sensors(dashboard, &snapshot),
        Err(error) => dashboard
            .cooler
            .device
            .set_text(&format!("Readings unavailable: {error}")),
    }
    apply_network(dashboard, network_footer, data.network);
}

fn apply_status(dashboard: &Dashboard, status: Result<client::ServiceStatus, String>) {
    let status = match status {
        Ok(status) => status,
        Err(error) => {
            ui_kit::set_dot_kind(&dashboard.dot, "dot-error");
            dashboard.headline.set_text("Service unavailable");
            dashboard.summary.set_text(&error);
            dashboard.devices.remove_all();
            clear(&dashboard.warnings);
            dashboard.warnings.append(&ui_kit::notice(
                "error",
                "Start the service with: sudo systemctl start mylianpc",
            ));
            dashboard.warnings.set_visible(true);
            return;
        }
    };
    let connected = status
        .devices
        .iter()
        .filter(|device| format!("{:?}", device.state).to_lowercase() == "connected")
        .count();
    let total = status.devices.len();
    if connected == total {
        ui_kit::set_dot_kind(&dashboard.dot, "dot-ok");
        dashboard.headline.set_text("All devices online");
    } else {
        ui_kit::set_dot_kind(&dashboard.dot, "dot-warn");
        dashboard
            .headline
            .set_text(&format!("{connected} of {total} devices online"));
    }
    dashboard.summary.set_text(&format!(
        "Profile {} · service {}",
        status.active_profile_name.as_deref().unwrap_or("none"),
        status.version
    ));
    dashboard.devices.remove_all();
    for device in &status.devices {
        let state = format!("{:?}", device.state).to_lowercase();
        let (word, kind) = ui_kit::state_words(&state);
        let chip = ui_kit::status_chip(short_device_name(&device.id), &format!("dot-{kind}"));
        chip.set_tooltip_text(Some(&format!("{} — {word}", device.name)));
        dashboard.devices.append(&chip);
    }
    clear(&dashboard.warnings);
    for warning in &status.warnings {
        dashboard.warnings.append(&ui_kit::notice("warning", warning));
    }
    dashboard.warnings.set_visible(!status.warnings.is_empty());
}

fn apply_sensors(dashboard: &Dashboard, snapshot: &Snapshot) {
    let value = |key: &str| snapshot.values.get(key).copied();

    // Processor
    let cpu = &dashboard.cpu;
    cpu.device
        .set_text(snapshot.names.cpu.as_deref().unwrap_or("CPU"));
    cpu.set_value(&number(snapshot, metrics::CPU_TEMP, 1), "°C");
    cpu.set_heat(value(metrics::CPU_TEMP), 80.0, 90.0);
    cpu.set_bar(
        "Load",
        &with_unit(snapshot, metrics::CPU_LOAD, "%", 0),
        percent(snapshot, metrics::CPU_LOAD) / 100.0,
    );
    cpu.set_stat(0, &with_unit(snapshot, metrics::CPU_CLOCK, "MHz", 0));
    cpu.set_stat(1, &with_unit(snapshot, metrics::CPU_POWER, "W", 1));

    // Graphics
    let gpu = &dashboard.gpu;
    gpu.device
        .set_text(snapshot.names.gpu.as_deref().unwrap_or("GPU"));
    gpu.set_value(&number(snapshot, metrics::GPU_TEMP, 1), "°C");
    gpu.set_heat(value(metrics::GPU_TEMP), 80.0, 88.0);
    gpu.set_bar(
        "Load",
        &with_unit(snapshot, metrics::GPU_LOAD, "%", 0),
        percent(snapshot, metrics::GPU_LOAD) / 100.0,
    );
    gpu.set_stat(0, &with_unit(snapshot, metrics::GPU_CLOCK, "MHz", 0));
    gpu.set_stat(1, &with_unit(snapshot, metrics::GPU_POWER, "W", 1));
    gpu.set_stat(
        2,
        &match (value(metrics::GPU_VRAM_USED), value(metrics::GPU_VRAM_TOTAL)) {
            (Some(used), Some(total)) => format!("{used:.1}/{total:.0} GB"),
            (Some(used), None) => format!("{used:.1} GB"),
            _ => "—".to_string(),
        },
    );

    // Memory
    let memory = &dashboard.memory;
    memory
        .device
        .set_text(snapshot.names.memory.as_deref().unwrap_or("Memory"));
    memory.set_value(&number(snapshot, metrics::RAM_LOAD, 0), "%");
    memory.set_bar(
        "In use",
        &match (value(metrics::RAM_USED_GB), value(metrics::RAM_TOTAL_GB)) {
            (Some(used), Some(total)) => format!("{used:.1} of {total:.1} GB"),
            _ => "—".to_string(),
        },
        percent(snapshot, metrics::RAM_LOAD) / 100.0,
    );
    memory.set_stat(0, &with_unit(snapshot, metrics::RAM_SPEED, "MT/s", 0));
    memory.set_stat(1, &with_unit(snapshot, metrics::RAM_TEMP, "°C", 1));
    memory.set_stat(
        2,
        match value(metrics::RAM_XMP) {
            Some(on) if on >= 0.5 => "On",
            Some(_) => "Off",
            None => "—",
        },
    );

    // Storage
    let storage = &dashboard.storage;
    let hottest = snapshot
        .storage
        .iter()
        .filter_map(|drive| drive.temperature_celsius)
        .fold(None, |max: Option<f64>, t| Some(max.map_or(t, |m| m.max(t))))
        .or(value(metrics::STORAGE_TEMP));
    storage.set_value(
        &hottest.map(|t| format!("{t:.0}")).unwrap_or_else(|| "—".into()),
        "°C",
    );
    storage.set_heat(hottest, 65.0, 75.0);
    let health = value(metrics::STORAGE_HEALTH).unwrap_or(0.0);
    storage.device.set_text(&match snapshot.storage.len() {
        0 => "No NVMe drives reported".to_string(),
        1 => "1 NVMe drive · hottest shown".to_string(),
        count => format!("{count} NVMe drives · hottest shown"),
    });
    storage.set_bar(
        "Remaining life",
        &if health > 0.0 { format!("{health:.0}%") } else { "unknown".to_string() },
        health / 100.0,
    );
    {
        let mut drives = dashboard.drives.borrow_mut();
        if drives.len() != snapshot.storage.len() {
            clear(&storage.footer);
            drives.clear();
            for _ in &snapshot.storage {
                let row = GtkBox::new(Orientation::Vertical, 4);
                let head = GtkBox::new(Orientation::Horizontal, 8);
                let name = label("", "kv-value");
                name.set_ellipsize(gtk::pango::EllipsizeMode::End);
                name.set_hexpand(true);
                let detail = label("", "kv-key");
                head.append(&name);
                head.append(&detail);
                let bar = ProgressBar::new();
                bar.add_css_class("blue");
                row.append(&head);
                row.append(&bar);
                storage.footer.append(&row);
                drives.push(DriveRow { name, detail, bar });
            }
        }
        for (row, drive) in drives.iter().zip(&snapshot.storage) {
            row.name.set_text(&drive.name);
            row.name.set_tooltip_text(Some(&drive.name));
            let temperature = drive
                .temperature_celsius
                .map(|t| format!("{t:.0} °C"))
                .unwrap_or_else(|| "—".to_string());
            let free = drive
                .free_bytes
                .map(|bytes| format!(" · {:.0} GB free", bytes as f64 / 1e9))
                .unwrap_or_default();
            row.detail.set_text(&format!("{temperature}{free}"));
            let used = match (drive.total_bytes, drive.free_bytes) {
                (Some(total), Some(free)) if total > 0 => 1.0 - free as f64 / total as f64,
                _ => 0.0,
            };
            row.bar.set_fraction(used.clamp(0.0, 1.0));
            row.bar.set_visible(drive.total_bytes.is_some());
        }
    }

    // Cooler
    let cooler = &dashboard.cooler;
    cooler.device.set_text(
        snapshot
            .names
            .cooler
            .as_deref()
            .unwrap_or("Cooler not detected"),
    );
    cooler.set_value(&number(snapshot, metrics::COOLANT_TEMP, 1), "°C");
    cooler.set_heat(value(metrics::COOLANT_TEMP), 40.0, 45.0);
    cooler.set_stat(0, &with_unit(snapshot, metrics::PUMP_RPM, "RPM", 0));
    let fans: Vec<f64> = [metrics::AIO_FAN1, metrics::AIO_FAN2, metrics::AIO_FAN3]
        .iter()
        .filter_map(|key| value(key))
        .collect();
    if fans.is_empty() {
        cooler.set_stat(1, "—");
        cooler.set_stat(2, "—");
    } else {
        let average = fans.iter().sum::<f64>() / fans.len() as f64;
        let low = fans.iter().copied().fold(f64::MAX, f64::min);
        let high = fans.iter().copied().fold(f64::MIN, f64::max);
        cooler.set_stat(1, &format!("{average:.0} RPM"));
        cooler.set_stat(2, &format!("{low:.0}–{high:.0}"));
    }

    // History
    if let Some(t) = value(metrics::CPU_TEMP) {
        dashboard.temperatures.push(0, t);
    }
    if let Some(t) = value(metrics::GPU_TEMP) {
        dashboard.temperatures.push(1, t);
    }
    if let Some(t) = value(metrics::COOLANT_TEMP) {
        dashboard.temperatures.push(2, t);
    }
}

fn apply_network(
    dashboard: &Dashboard,
    footer: &Label,
    network: Result<NetworkSnapshot, String>,
) {
    let card = &dashboard.network;
    let Ok(network) = network else {
        card.set_value("—", "");
        card.device.set_text("Connection information unavailable");
        footer.set_text("");
        return;
    };
    let download = rate_text(network.download_bytes_per_second);
    let (number, unit) = download.split_once(' ').unwrap_or((&download, ""));
    card.set_value(number, &format!("{unit} down"));
    let name = network
        .ssid
        .as_deref()
        .or(network.primary.as_deref())
        .unwrap_or("network");
    card.device.set_text(&match network.signal_dbm {
        Some(signal) => format!("{name} · {signal} dBm"),
        None => name.to_string(),
    });
    card.set_stat(0, &rate_text(network.upload_bytes_per_second));
    card.set_stat(1, &format!("{:.2} GB", network.downloaded_today_gb));
    card.set_stat(2, &format!("{:.2} GB", network.uploaded_today_gb));
    let ipv4 = network
        .interfaces
        .iter()
        .find(|interface| Some(&interface.name) == network.primary.as_ref())
        .and_then(|interface| interface.ipv4.first())
        .cloned()
        .unwrap_or_else(|| "—".to_string());
    footer.set_text(&format!(
        "IP {ipv4} · gateway {} · DNS {}",
        network.gateway.as_deref().unwrap_or("—"),
        if network.dns.is_empty() {
            "—".to_string()
        } else {
            network.dns.join(", ")
        },
    ));
    dashboard
        .traffic
        .push(0, network.download_bytes_per_second);
    dashboard.traffic.push(1, network.upload_bytes_per_second);
}
