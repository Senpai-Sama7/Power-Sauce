//! PowerSauce GUI - Native GTK4 Application
//!
//! A modern, native Linux desktop application for power management.

use gtk4::prelude::*;
use gtk4::{
    gdk, glib, Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Grid,
    Label, LevelBar, Orientation,
};
use powersauce::{PowerProfile, PowerSauce};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::Mutex;

const APP_ID: &str = "io.github.senpai_sama7.powersauce";
const CSS: &str = r#"
window {
    background-color: #0b0b14;
    color: #e0e0e0;
}

.main-container {
    padding: 16px;
    background: radial-gradient(circle at top right, #1a1a2e 0%, #0b0b14 100%);
}

.glass-card {
    background: rgba(26, 26, 46, 0.4);
    backdrop-filter: blur(20px);
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 20px;
    padding: 24px;
    margin: 10px;
}

.header-title {
    color: #ffffff;
    font-size: 32px;
    font-weight: 800;
    letter-spacing: -0.5px;
}

.header-subtitle {
    color: rgba(255, 255, 255, 0.5);
    font-size: 14px;
    margin-top: 4px;
}

.card-title {
    color: #ffffff;
    font-size: 18px;
    font-weight: 700;
    margin-bottom: 20px;
}

.stat-label {
    color: rgba(255, 255, 255, 0.4);
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
}

.stat-value {
    color: #ffffff;
    font-size: 15px;
    font-weight: 700;
}

.profile-button {
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 16px;
    padding: 20px;
    transition: all 300ms ease;
    min-height: 100px;
}

.profile-button:hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.3);
}

.profile-button.active {
    background: rgba(0, 242, 254, 0.1);
    border-color: #00f2fe;
    box-shadow: 0 0 20px rgba(0, 242, 254, 0.2);
}

.profile-power-saver.active {
    border-color: #00ff87;
    background: rgba(0, 255, 135, 0.1);
}

.profile-performance.active {
    border-color: #ff0055;
    background: rgba(255, 0, 85, 0.1);
}

levelbar trough {
    background-color: rgba(255, 255, 255, 0.05);
    border-radius: 10px;
    min-height: 12px;
}

levelbar block {
    border-radius: 8px;
}

.cpu-bar block.filled {
    background: linear-gradient(to right, #00f2fe, #4facfe);
}

.battery-bar block.filled {
    background: linear-gradient(to right, #b827fc, #2c16fa);
}
.thermal-bar block.filled {
    background: linear-gradient(to right, #ffd200, #f7971e);
}
.power-bar block.filled {
    background: linear-gradient(to right, #ff00cc, #333399);
}

.status-indicator {
    padding: 12px 20px;
    border-radius: 12px;
    font-size: 12px;
    font-weight: 700;
}

.status-text {
    color: #00ff87;
}

.status-error {
    color: #ff0055;
}
"#;

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();

    app.connect_startup(|_| load_css());
    app.connect_activate(build_ui);

    app.run()
}

fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_data(CSS);

    gtk4::style_context_add_provider_for_display(
        &gdk::Display::default().expect("Could not get default display"),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn show_fatal_error(app: &Application, message: &str) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("PowerSauce - Error")
        .default_width(480)
        .default_height(240)
        .build();

    let label = Label::new(Some(message));
    label.set_wrap(true);
    label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    label.set_margin_top(24);
    label.set_margin_bottom(24);
    label.set_margin_start(24);
    label.set_margin_end(24);
    label.set_halign(Align::Start);

    window.set_child(Some(&label));
    window.present();
}

fn build_ui(app: &Application) {
    // Create async runtime
    let runtime = match Runtime::new() {
        Ok(rt) => Arc::new(rt),
        Err(e) => {
            show_fatal_error(app, &format!("Failed to create Tokio runtime: {}", e));
            return;
        }
    };

    // Initialize PowerSauce
    let powersauce = match runtime.block_on(async { PowerSauce::new().await }) {
        Ok(ps) => Arc::new(Mutex::new(ps)),
        Err(e) => {
            show_fatal_error(app, &format!("Failed to initialize PowerSauce: {}", e));
            return;
        }
    };

    // Main window
    let window = ApplicationWindow::builder()
        .application(app)
        .title("PowerSauce")
        .default_width(800)
        .default_height(600)
        .build();

    // Main container
    let main_box = GtkBox::new(Orientation::Vertical, 0);
    main_box.add_css_class("main-container");

    // Header
    let header = create_header();
    main_box.append(&header);

    // Content area
    let content = GtkBox::new(Orientation::Vertical, 0);
    content.set_margin_start(10);
    content.set_margin_end(10);

    // Status bar (created early so profile actions can update it)
    let (status_bar, status_label) = create_status_bar();
    let status_label = Rc::new(status_label);

    // Profile section
    let (profile_section, profile_buttons) =
        create_profile_section(powersauce.clone(), runtime.clone(), status_label.clone());
    content.append(&profile_section);

    // Stats cards
    let stats_grid = Grid::new();
    stats_grid.set_column_spacing(10);
    stats_grid.set_row_spacing(10);
    stats_grid.set_column_homogeneous(true);

    // Create refreshable labels
    let cpu_labels = Rc::new(RefCell::new(CpuLabels::default()));
    let battery_labels = Rc::new(RefCell::new(BatteryLabels::default()));
    let cpu_card = create_cpu_card(cpu_labels.clone());
    let battery_card = create_battery_card(battery_labels.clone());

    stats_grid.attach(&cpu_card, 0, 0, 1, 1);
    stats_grid.attach(&battery_card, 1, 0, 1, 1);

    content.append(&stats_grid);

    // Status bar
    content.append(&status_bar);

    main_box.append(&content);
    window.set_child(Some(&main_box));

    // Setup refresh timer
    let ps_clone = powersauce.clone();
    let rt_clone = runtime.clone();
    let cpu_labels_clone = cpu_labels.clone();
    let battery_labels_clone = battery_labels.clone();
    let profile_buttons_clone = profile_buttons.clone();
    let status_label_clone = status_label.clone();

    glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
        refresh_stats(
            &ps_clone,
            &rt_clone,
            &cpu_labels_clone,
            &battery_labels_clone,
            &profile_buttons_clone,
            &status_label_clone,
        );
        glib::ControlFlow::Continue
    });

    // Initial refresh
    refresh_stats(
        &powersauce,
        &runtime,
        &cpu_labels,
        &battery_labels,
        &profile_buttons,
        &status_label,
    );

    window.present();
}

fn create_header() -> GtkBox {
    let header_box = GtkBox::new(Orientation::Vertical, 4);
    header_box.set_margin_bottom(20);

    let title = Label::new(Some("⚡ PowerSauce"));
    title.add_css_class("header-title");
    title.set_halign(Align::Start);

    let subtitle = Label::new(Some("Advanced Linux Power Intelligence"));
    subtitle.add_css_class("header-subtitle");
    subtitle.set_halign(Align::Start);

    header_box.append(&title);
    header_box.append(&subtitle);

    header_box
}

fn create_profile_section(
    powersauce: Arc<Mutex<PowerSauce>>,
    runtime: Arc<Runtime>,
    status_label: Rc<Label>,
) -> (GtkBox, Rc<RefCell<Vec<Button>>>) {
    let section = GtkBox::new(Orientation::Vertical, 8);
    section.add_css_class("glass-card");

    let title = Label::new(Some("Power Profile"));
    title.add_css_class("card-title");
    title.set_halign(Align::Start);
    section.append(&title);

    let buttons_box = GtkBox::new(Orientation::Horizontal, 12);
    buttons_box.set_homogeneous(true);

    // Get current profile
    let current_profile = runtime.block_on(async {
        let ps = powersauce.lock().await;
        ps.try_get_profile().await.unwrap_or(None)
    });

    let profiles = [
        (
            "🔋 Power Saver",
            "Maximum battery life",
            PowerProfile::PowerSaver,
            "profile-power-saver",
        ),
        (
            "⚖️ Balanced",
            "Balance performance & power",
            PowerProfile::Balanced,
            "profile-balanced",
        ),
        (
            "🚀 Performance",
            "Maximum performance",
            PowerProfile::Performance,
            "profile-performance",
        ),
    ];

    let buttons: Rc<RefCell<Vec<Button>>> = Rc::new(RefCell::new(Vec::new()));

    for (name, desc, profile, class) in profiles {
        let button = Button::new();
        button.add_css_class("profile-button");
        button.add_css_class(class);

        let btn_content = GtkBox::new(Orientation::Vertical, 4);
        let btn_title = Label::new(Some(name));
        btn_title.add_css_class("stat-value");
        let btn_desc = Label::new(Some(desc));
        btn_desc.add_css_class("stat-label");
        btn_content.append(&btn_title);
        btn_content.append(&btn_desc);
        button.set_child(Some(&btn_content));

        if current_profile == Some(profile) {
            button.add_css_class("active");
        }

        let ps = powersauce.clone();
        let rt = runtime.clone();
        let btns = buttons.clone();
        let status_label = status_label.clone();

        button.connect_clicked(move |clicked_btn| {
            // Set profile
            let ps = ps.clone();
            let result = rt.block_on(async {
                let ps = ps.lock().await;
                ps.set_profile(profile).await
            });

            match result {
                Ok(()) => {
                    // Remove active from all buttons
                    for btn in btns.borrow().iter() {
                        btn.remove_css_class("active");
                    }
                    // Add active to clicked button
                    clicked_btn.add_css_class("active");
                    status_label.remove_css_class("status-error");
                    status_label.add_css_class("status-text");
                    status_label.set_text(&format!("● Profile set to {}", profile));
                }
                Err(e) => {
                    status_label.remove_css_class("status-text");
                    status_label.add_css_class("status-error");
                    status_label.set_text(&format!("● Error: {}", e));
                }
            }
        });

        buttons.borrow_mut().push(button.clone());
        buttons_box.append(&button);
    }

    section.append(&buttons_box);
    (section, buttons)
}

#[derive(Default)]
struct CpuLabels {
    driver: Option<Label>,
    governor: Option<Label>,
    frequency: Option<Label>,
    epp: Option<Label>,
    cpus: Option<Label>,
    temp: Option<Label>,
    freq_bar: Option<LevelBar>,
    temp_bar: Option<LevelBar>,
}

#[derive(Default)]
struct BatteryLabels {
    status: Option<Label>,
    capacity: Option<Label>,
    ac: Option<Label>,
    cycles: Option<Label>,
    power: Option<Label>,
    battery_bar: Option<LevelBar>,
    power_bar: Option<LevelBar>,
}

fn create_cpu_card(labels: Rc<RefCell<CpuLabels>>) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("glass-card");

    let title = Label::new(Some("🖥️ CPU TELEMETRY"));
    title.add_css_class("card-title");
    title.set_halign(Align::Start);
    card.append(&title);

    let grid = Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(16);

    let mut row = 0;

    // Frequency bar
    let freq_bar = LevelBar::new();
    freq_bar.set_min_value(0.0);
    freq_bar.set_max_value(100.0);
    freq_bar.set_hexpand(true);
    freq_bar.add_css_class("cpu-bar");
    grid.attach(&freq_bar, 0, row, 2, 1);
    labels.borrow_mut().freq_bar = Some(freq_bar);
    row += 1;

    // Thermal bar
    let temp_bar = LevelBar::new();
    temp_bar.set_min_value(0.0);
    temp_bar.set_max_value(100.0);
    temp_bar.set_hexpand(true);
    temp_bar.add_css_class("thermal-bar");
    grid.attach(&temp_bar, 0, row, 2, 1);
    labels.borrow_mut().temp_bar = Some(temp_bar);
    row += 1;

    // Stats
    let stat_items = [
        ("Driver", "driver"),
        ("Governor", "governor"),
        ("Frequency", "frequency"),
        ("EPP", "epp"),
        ("Online CPUs", "cpus"),
        ("Core Temp", "temp"),
    ];

    for (label_text, field) in stat_items {
        let label = Label::new(Some(label_text));
        label.add_css_class("stat-label");
        label.set_halign(Align::Start);
        grid.attach(&label, 0, row, 1, 1);

        let value = Label::new(Some("--"));
        value.add_css_class("stat-value");
        value.set_halign(Align::End);
        grid.attach(&value, 1, row, 1, 1);

        match field {
            "driver" => labels.borrow_mut().driver = Some(value),
            "governor" => labels.borrow_mut().governor = Some(value),
            "frequency" => labels.borrow_mut().frequency = Some(value),
            "epp" => labels.borrow_mut().epp = Some(value),
            "cpus" => labels.borrow_mut().cpus = Some(value),
            "temp" => labels.borrow_mut().temp = Some(value),
            _ => {}
        }

        row += 1;
    }

    card.append(&grid);
    card
}

fn create_battery_card(labels: Rc<RefCell<BatteryLabels>>) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("glass-card");

    let title = Label::new(Some("🔋 BATTERY INTELLIGENCE"));
    title.add_css_class("card-title");
    title.set_halign(Align::Start);
    card.append(&title);

    let grid = Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(16);

    let mut row = 0;

    // Battery bar
    let battery_bar = LevelBar::new();
    battery_bar.set_min_value(0.0);
    battery_bar.set_max_value(100.0);
    battery_bar.set_hexpand(true);
    battery_bar.add_css_class("battery-bar");
    grid.attach(&battery_bar, 0, row, 2, 1);
    labels.borrow_mut().battery_bar = Some(battery_bar);
    row += 1;

    // Power bar
    let power_bar = LevelBar::new();
    power_bar.set_min_value(0.0);
    power_bar.set_max_value(65.0); // Assume 65W max for scale
    power_bar.set_hexpand(true);
    power_bar.add_css_class("power-bar");
    grid.attach(&power_bar, 0, row, 2, 1);
    labels.borrow_mut().power_bar = Some(power_bar);
    row += 1;

    let stat_items = [
        ("Status", "status"),
        ("Capacity", "capacity"),
        ("AC Power", "ac"),
        ("Cycles", "cycles"),
        ("Power Draw", "power"),
    ];

    for (label_text, field) in stat_items {
        let label = Label::new(Some(label_text));
        label.add_css_class("stat-label");
        label.set_halign(Align::Start);
        grid.attach(&label, 0, row, 1, 1);

        let value = Label::new(Some("--"));
        value.add_css_class("stat-value");
        value.set_halign(Align::End);
        grid.attach(&value, 1, row, 1, 1);

        match field {
            "status" => labels.borrow_mut().status = Some(value),
            "capacity" => labels.borrow_mut().capacity = Some(value),
            "ac" => labels.borrow_mut().ac = Some(value),
            "cycles" => labels.borrow_mut().cycles = Some(value),
            "power" => labels.borrow_mut().power = Some(value),
            _ => {}
        }

        row += 1;
    }

    card.append(&grid);
    card
}

fn create_status_bar() -> (GtkBox, Label) {
    let bar = GtkBox::new(Orientation::Horizontal, 8);
    bar.add_css_class("glass-card");
    bar.add_css_class("status-indicator");

    let status = Label::new(Some("● SYSTEM OPERATIONAL"));
    status.add_css_class("status-text");

    bar.append(&status);
    (bar, status)
}

fn refresh_stats(
    powersauce: &Arc<Mutex<PowerSauce>>,
    runtime: &Arc<Runtime>,
    cpu_labels: &Rc<RefCell<CpuLabels>>,
    battery_labels: &Rc<RefCell<BatteryLabels>>,
    profile_buttons: &Rc<RefCell<Vec<Button>>>,
    status_label: &Rc<Label>,
) {
    runtime.block_on(async {
        let ps = powersauce.lock().await;

        // Fetch atomic status
        let status = match ps.status().await {
            Ok(s) => s,
            Err(_) => return, // Handle error gracefully
        };

        // Run auto-scheduler
        let _ = ps.scheduler().check_auto_switch(&status).await;

        // Update CPU stats
        let cpu_info = &status.cpu_info;
        let labels = cpu_labels.borrow();

        if let Some(ref label) = labels.driver {
            label.set_text(cpu_info.driver.as_deref().unwrap_or("Unknown"));
        }
        if let Some(ref label) = labels.governor {
            label.set_text(cpu_info.governor.as_deref().unwrap_or("Unknown"));
        }
        if let Some(ref label) = labels.frequency {
            label.set_text(&format!("{} MHz", cpu_info.cur_freq_mhz.unwrap_or(0)));
        }
        if let Some(ref label) = labels.epp {
            label.set_text(cpu_info.energy_perf_preference.as_deref().unwrap_or("N/A"));
        }
        if let Some(ref label) = labels.cpus {
            label.set_text(&format!("{}", cpu_info.online_cpus));
        }
        if let Some(ref bar) = labels.freq_bar {
            let cur = cpu_info.cur_freq_mhz.unwrap_or(0) as f64;
            let max = cpu_info.max_freq_mhz.unwrap_or(1) as f64;
            bar.set_value((cur / max) * 100.0);
        }
        if let Some(ref label) = labels.temp {
            label.set_text(&format!("{:.1} °C", cpu_info.temp_c.unwrap_or(0.0)));
        }
        if let Some(ref bar) = labels.temp_bar {
            bar.set_value(cpu_info.temp_c.unwrap_or(0.0) as f64);
        }

        // Update battery stats
        let battery_info = &status.battery_info;
        let labels = battery_labels.borrow();

        if let Some(ref label) = labels.status {
            label.set_text(&format!("{}", battery_info.status));
        }
        if let Some(ref label) = labels.capacity {
            let cap = battery_info.capacity_percent.unwrap_or(0);
            label.set_text(&format!("{}%", cap));
        }
        if let Some(ref label) = labels.ac {
            label.set_text(if battery_info.ac_online {
                "Connected"
            } else {
                "Disconnected"
            });
        }
        if let Some(ref label) = labels.cycles {
            label.set_text(&format!("{}", battery_info.cycle_count.unwrap_or(0)));
        }
        if let Some(ref bar) = labels.battery_bar {
            bar.set_value(battery_info.capacity_percent.unwrap_or(0) as f64);
        }
        if let Some(ref label) = labels.power {
            let watts = battery_info.power_now.unwrap_or(0) as f32 / 1_000_000.0;
            label.set_text(&format!("{:.2} W", watts));
        }
        if let Some(ref bar) = labels.power_bar {
            let watts = battery_info.power_now.unwrap_or(0) as f64 / 1_000_000.0;
            bar.set_value(watts);
        }

        // Sync profile buttons
        if let Some(current_profile) = status.current_profile {
            let buttons = profile_buttons.borrow();
            let profiles = [
                PowerProfile::PowerSaver,
                PowerProfile::Balanced,
                PowerProfile::Performance,
            ];

            for (i, btn) in buttons.iter().enumerate() {
                if i < profiles.len() {
                    if profiles[i] == current_profile {
                        btn.add_css_class("active");
                    } else {
                        btn.remove_css_class("active");
                    }
                }
            }
        }

        // Update status label if there's a profile error
        if let Some(ref err) = status.profile_error {
            status_label.remove_css_class("status-text");
            status_label.add_css_class("status-error");
            status_label.set_text(&format!("● Daemon Error: {}", err));
        } else if status_label.has_css_class("status-error") {
            // Clear error if daemon is back
            status_label.remove_css_class("status-error");
            status_label.add_css_class("status-text");
            status_label.set_text("● Daemon Connected");
        }
    });
}
