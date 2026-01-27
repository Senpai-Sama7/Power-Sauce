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
    background-color: #1a1a2e;
}

.main-header {
    background: linear-gradient(135deg, #16213e 0%, #0f3460 100%);
    padding: 20px;
    border-radius: 12px;
    margin: 10px;
}

.header-title {
    color: #00d9ff;
    font-size: 28px;
    font-weight: bold;
}

.header-subtitle {
    color: #a0a0a0;
    font-size: 14px;
}

.card {
    background-color: #16213e;
    border-radius: 12px;
    padding: 20px;
    margin: 8px;
}

.card-title {
    color: #ffffff;
    font-size: 16px;
    font-weight: bold;
    margin-bottom: 12px;
}

.stat-label {
    color: #808080;
    font-size: 12px;
}

.stat-value {
    color: #ffffff;
    font-size: 14px;
    font-weight: 500;
}

.stat-value-primary {
    color: #00d9ff;
    font-size: 18px;
    font-weight: bold;
}

.profile-button {
    background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
    color: #ffffff;
    border: 2px solid #0f3460;
    border-radius: 12px;
    padding: 16px 24px;
    font-size: 14px;
    font-weight: 500;
    transition: all 200ms ease;
    min-height: 80px;
}

.profile-button:hover {
    border-color: #00d9ff;
    background: linear-gradient(135deg, #16213e 0%, #1a1a2e 100%);
}

.profile-button.active {
    border-color: #00d9ff;
    background: linear-gradient(135deg, #0f3460 0%, #16213e 100%);
    box-shadow: 0 0 20px rgba(0, 217, 255, 0.3);
}

.profile-power-saver {
    border-color: #4ade80;
}

.profile-power-saver.active {
    border-color: #4ade80;
    box-shadow: 0 0 20px rgba(74, 222, 128, 0.3);
}

.profile-balanced {
    border-color: #fbbf24;
}

.profile-balanced.active {
    border-color: #fbbf24;
    box-shadow: 0 0 20px rgba(251, 191, 36, 0.3);
}

.profile-performance {
    border-color: #f87171;
}

.profile-performance.active {
    border-color: #f87171;
    box-shadow: 0 0 20px rgba(248, 113, 113, 0.3);
}

.status-bar {
    background-color: #0f0f1a;
    padding: 8px 16px;
    border-radius: 8px;
    margin: 8px;
}

.status-text {
    color: #4ade80;
    font-size: 12px;
}

.status-error {
    color: #f87171;
    font-size: 12px;
}

.battery-gauge {
    min-height: 24px;
}

.battery-low .battery-gauge trough {
    background-color: rgba(248, 113, 113, 0.3);
}

.battery-medium .battery-gauge trough {
    background-color: rgba(251, 191, 36, 0.3);
}

.battery-high .battery-gauge trough {
    background-color: rgba(74, 222, 128, 0.3);
}

levelbar block.filled {
    background-color: #00d9ff;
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
    header_box.add_css_class("main-header");

    let title = Label::new(Some("⚡ PowerSauce"));
    title.add_css_class("header-title");
    title.set_halign(Align::Start);

    let subtitle = Label::new(Some("Linux Power Management"));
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
    section.add_css_class("card");
    section.set_margin_top(10);
    section.set_margin_bottom(10);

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
    freq_bar: Option<LevelBar>,
}

#[derive(Default)]
struct BatteryLabels {
    status: Option<Label>,
    capacity: Option<Label>,
    ac: Option<Label>,
    cycles: Option<Label>,
    battery_bar: Option<LevelBar>,
}

fn create_cpu_card(labels: Rc<RefCell<CpuLabels>>) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("card");

    let title = Label::new(Some("🖥️ CPU Information"));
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
    freq_bar.add_css_class("battery-gauge");
    grid.attach(&freq_bar, 0, row, 2, 1);
    labels.borrow_mut().freq_bar = Some(freq_bar);
    row += 1;

    // Stats
    let stat_items = [
        ("Driver", "driver"),
        ("Governor", "governor"),
        ("Frequency", "frequency"),
        ("EPP", "epp"),
        ("Online CPUs", "cpus"),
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
            _ => {}
        }

        row += 1;
    }

    card.append(&grid);
    card
}

fn create_battery_card(labels: Rc<RefCell<BatteryLabels>>) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("card");

    let title = Label::new(Some("🔋 Battery Status"));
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
    battery_bar.add_css_class("battery-gauge");
    grid.attach(&battery_bar, 0, row, 2, 1);
    labels.borrow_mut().battery_bar = Some(battery_bar);
    row += 1;

    let stat_items = [
        ("Status", "status"),
        ("Capacity", "capacity"),
        ("AC Power", "ac"),
        ("Cycles", "cycles"),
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
            _ => {}
        }

        row += 1;
    }

    card.append(&grid);
    card
}

fn create_status_bar() -> (GtkBox, Label) {
    let bar = GtkBox::new(Orientation::Horizontal, 8);
    bar.add_css_class("status-bar");
    bar.set_margin_top(10);

    let status = Label::new(Some("● System Ready"));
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
