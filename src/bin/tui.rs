//! PowerSauce TUI - Terminal User Interface
//!
//! A beautiful, interactive terminal interface for power management.

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use powersauce::{PowerProfile, PowerSauce, PowerSauceError, SystemStatus};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    prelude::*,
    style::{Color, Modifier, Style},
    symbols,
    widgets::{
        Block, BorderType, Borders, Gauge, List, ListItem, ListState, Paragraph, Tabs, Wrap,
    },
    Frame, Terminal,
};
use std::{io, time::Duration};
use tokio::runtime::Runtime;

const REFRESH_RATE_MS: u64 = 1000;

/// Application state
struct App {
    /// PowerSauce instance
    powersauce: PowerSauce,
    /// Tokio runtime for async operations
    runtime: Runtime,
    /// Current tab index
    current_tab: usize,
    /// Profile selection state
    profile_state: ListState,
    /// Selected profile index
    selected_profile: usize,
    /// Status message
    status_message: Option<(String, bool)>, // (message, is_error)
    /// Current system status
    current_status: Option<SystemStatus>,
    /// Should quit
    should_quit: bool,
}

impl App {
    fn new() -> Result<Self, PowerSauceError> {
        let runtime = Runtime::new().map_err(|e| {
            PowerSauceError::NotSupported(format!("Failed to create runtime: {}", e))
        })?;

        let powersauce = runtime.block_on(PowerSauce::new())?;

        let mut profile_state = ListState::default();
        profile_state.select(Some(0));

        Ok(Self {
            powersauce,
            runtime,
            current_tab: 0,
            profile_state,
            selected_profile: 0,
            status_message: None,
            current_status: None,
            should_quit: false,
        })
    }

    fn next_tab(&mut self) {
        self.current_tab = (self.current_tab + 1) % 3;
    }

    fn prev_tab(&mut self) {
        self.current_tab = if self.current_tab == 0 {
            2
        } else {
            self.current_tab - 1
        };
    }

    fn next_profile(&mut self) {
        self.selected_profile = (self.selected_profile + 1) % 3;
        self.profile_state.select(Some(self.selected_profile));
    }

    fn prev_profile(&mut self) {
        self.selected_profile = if self.selected_profile == 0 {
            2
        } else {
            self.selected_profile - 1
        };
        self.profile_state.select(Some(self.selected_profile));
    }

    fn apply_profile(&mut self) {
        let profiles = [
            PowerProfile::PowerSaver,
            PowerProfile::Balanced,
            PowerProfile::Performance,
        ];
        let profile = profiles[self.selected_profile];

        match self.runtime.block_on(self.powersauce.set_profile(profile)) {
            Ok(()) => {
                self.status_message = Some((format!("✓ Profile changed to '{}'", profile), false));
            }
            Err(e) => {
                self.status_message = Some((format!("✗ Error: {}", e), true));
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create app
    let mut app = App::new()?;

    // Setup terminal (after successful app initialization)
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Main loop
    let result = run_app(&mut terminal, &mut app);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = result {
        eprintln!("Error: {}", err);
    }

    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    loop {
        // Update status atomicly
        app.current_status = app.runtime.block_on(app.powersauce.status()).ok();

        terminal.draw(|f| ui(f, app))?;

        if event::poll(Duration::from_millis(REFRESH_RATE_MS))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
                        KeyCode::Tab => app.next_tab(),
                        KeyCode::BackTab => app.prev_tab(),
                        KeyCode::Char('1') => app.current_tab = 0,
                        KeyCode::Char('2') => app.current_tab = 1,
                        KeyCode::Char('3') => app.current_tab = 2,
                        KeyCode::Up | KeyCode::Char('k') => app.prev_profile(),
                        KeyCode::Down | KeyCode::Char('j') => app.next_profile(),
                        KeyCode::Enter | KeyCode::Char(' ') => {
                            if app.current_tab == 2 {
                                app.apply_profile();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn ui(f: &mut Frame, app: &mut App) {
    let size = f.area();

    // Main layout
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Length(3), // Tabs
            Constraint::Min(10),   // Content
            Constraint::Length(3), // Status bar
        ])
        .split(size);

    // Header
    render_header(f, chunks[0]);

    // Tabs
    render_tabs(f, chunks[1], app.current_tab);

    // Content based on tab
    match app.current_tab {
        0 => render_overview(f, chunks[2], app),
        1 => render_cpu_details(f, chunks[2], app),
        2 => render_profile_selector(f, chunks[2], app),
        _ => {}
    }

    // Status bar
    render_status_bar(f, chunks[3], app);
}

fn render_header(f: &mut Frame, area: Rect) {
    let header = Paragraph::new("⚡ PowerSauce - Linux Power Management")
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::Cyan)),
        );
    f.render_widget(header, area);
}

fn render_tabs(f: &mut Frame, area: Rect, selected: usize) {
    let titles = vec!["Overview", "CPU Details", "Set Profile"];
    let tabs = Tabs::new(titles)
        .select(selected)
        .style(Style::default().fg(Color::White))
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .divider(symbols::DOT)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" Tabs [1-3] ")
                .title_style(Style::default().fg(Color::Gray)),
        );
    f.render_widget(tabs, area);
}

fn render_overview(f: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Left: Power Profile and Battery
    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(5)])
        .split(chunks[0]);

    // Current profile
    let current_profile = app.current_status.as_ref().and_then(|s| s.current_profile);
    let (profile_color, profile_text) = match current_profile {
        Some(profile) => (
            match profile {
                PowerProfile::PowerSaver => Color::Green,
                PowerProfile::Balanced => Color::Yellow,
                PowerProfile::Performance => Color::Red,
            },
            format!(
                "\n  Current Profile: {}\n  {}",
                profile,
                profile.description()
            ),
        ),
        None => {
            let error_msg = app
                .current_status
                .as_ref()
                .and_then(|s| s.profile_error.as_deref())
                .unwrap_or("power-profiles-daemon not available");
            (
                Color::Gray,
                format!("\n  Current Profile: unavailable\n  {}", error_msg),
            )
        }
    };

    let profile_widget = Paragraph::new(profile_text)
        .style(Style::default().fg(profile_color))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" ⚡ Power Profile ")
                .border_style(Style::default().fg(profile_color)),
        );
    f.render_widget(profile_widget, left_chunks[0]);

    // Battery info
    if let Some(info) = app.current_status.as_ref().map(|s| &s.battery_info) {
        let capacity = info.capacity_percent.unwrap_or(0);
        let battery_color = if capacity > 50 {
            Color::Green
        } else if capacity > 20 {
            Color::Yellow
        } else {
            Color::Red
        };

        let battery_icon = if info.ac_online { "🔌" } else { "🔋" };
        let status_icon = match info.status {
            powersauce::battery_manager::BatteryStatus::Charging => "⚡",
            powersauce::battery_manager::BatteryStatus::Discharging => "↓",
            powersauce::battery_manager::BatteryStatus::Full => "✓",
            _ => "",
        };

        let gauge = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(format!(" {} Battery {} ", battery_icon, status_icon)),
            )
            .gauge_style(Style::default().fg(battery_color).bg(Color::DarkGray))
            .percent(capacity as u16)
            .label(format!(
                "{}% - {} | AC: {}",
                capacity,
                info.status,
                if info.ac_online {
                    "Connected"
                } else {
                    "Disconnected"
                }
            ));
        f.render_widget(gauge, left_chunks[1]);
    }

    // Right: CPU info
    if let Some(cpu_info) = app.current_status.as_ref().map(|s| &s.cpu_info) {
        let cpu_text = vec![
            Line::from(vec![
                Span::styled("Driver:    ", Style::default().fg(Color::Gray)),
                Span::styled(
                    cpu_info.driver.as_deref().unwrap_or("unknown"),
                    Style::default().fg(Color::Cyan),
                ),
            ]),
            Line::from(vec![
                Span::styled("Governor:  ", Style::default().fg(Color::Gray)),
                Span::styled(
                    cpu_info.governor.as_deref().unwrap_or("unknown"),
                    Style::default().fg(Color::Yellow),
                ),
            ]),
            Line::from(vec![
                Span::styled("Current:   ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("{} MHz", cpu_info.cur_freq_mhz.unwrap_or(0)),
                    Style::default().fg(Color::Green),
                ),
            ]),
            Line::from(vec![
                Span::styled("Range:     ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!(
                        "{} - {} MHz",
                        cpu_info.min_freq_mhz.unwrap_or(0),
                        cpu_info.max_freq_mhz.unwrap_or(0)
                    ),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("EPP:       ", Style::default().fg(Color::Gray)),
                Span::styled(
                    cpu_info.energy_perf_preference.as_deref().unwrap_or("N/A"),
                    Style::default().fg(Color::Magenta),
                ),
            ]),
            Line::from(vec![
                Span::styled("CPUs:      ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("{} online", cpu_info.online_cpus),
                    Style::default().fg(Color::White),
                ),
            ]),
        ];

        let cpu_widget = Paragraph::new(cpu_text)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" 🖥️  CPU Information "),
            )
            .wrap(Wrap { trim: true });
        f.render_widget(cpu_widget, chunks[1]);
    }
}

fn render_cpu_details(f: &mut Frame, area: Rect, app: &App) {
    if let Some(cpu_info) = app.current_status.as_ref().map(|s| &s.cpu_info) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        // Frequency gauge
        let cur = cpu_info.cur_freq_mhz.unwrap_or(0);
        let max = cpu_info.max_freq_mhz.unwrap_or(1);
        let percent = ((cur as f64 / max as f64) * 100.0) as u16;

        let freq_gauge = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" CPU Frequency "),
            )
            .gauge_style(
                Style::default()
                    .fg(if percent > 80 {
                        Color::Red
                    } else if percent > 50 {
                        Color::Yellow
                    } else {
                        Color::Green
                    })
                    .bg(Color::DarkGray),
            )
            .percent(percent.min(100))
            .label(format!("{} / {} MHz ({}%)", cur, max, percent));
        f.render_widget(freq_gauge, chunks[0]);

        // Details
        let mut details = vec![
            Line::from(""),
            Line::from(vec![
                Span::styled("  Available Governors: ", Style::default().fg(Color::Gray)),
                Span::styled(
                    cpu_info.available_governors.join(", "),
                    Style::default().fg(Color::Cyan),
                ),
            ]),
        ];

        if !cpu_info.available_epp.is_empty() {
            details.push(Line::from(vec![
                Span::styled("  Available EPP:       ", Style::default().fg(Color::Gray)),
                Span::styled(
                    cpu_info.available_epp.join(", "),
                    Style::default().fg(Color::Magenta),
                ),
            ]));
        }

        if let Some(boost) = cpu_info.boost_enabled {
            details.push(Line::from(vec![
                Span::styled("  Boost Enabled:       ", Style::default().fg(Color::Gray)),
                Span::styled(
                    if boost { "Yes" } else { "No" },
                    Style::default().fg(if boost { Color::Green } else { Color::Red }),
                ),
            ]));
        }

        let details_widget = Paragraph::new(details).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" CPU Details "),
        );
        f.render_widget(details_widget, chunks[1]);
    }
}

fn render_profile_selector(f: &mut Frame, area: Rect, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    let current_profile = app.current_status.as_ref().and_then(|s| s.current_profile);
    let profiles = [
        ("🔋 Power Saver", PowerProfile::PowerSaver, Color::Green),
        ("⚖️  Balanced", PowerProfile::Balanced, Color::Yellow),
        ("🚀 Performance", PowerProfile::Performance, Color::Red),
    ];

    let items: Vec<ListItem> = profiles
        .iter()
        .enumerate()
        .map(|(i, (name, profile, color))| {
            let is_current = current_profile == Some(*profile);
            let marker = if is_current { " ● " } else { "   " };
            let style = if i == app.selected_profile {
                Style::default()
                    .fg(*color)
                    .add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else if is_current {
                Style::default().fg(*color).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(*color)
            };
            ListItem::new(format!("{}{}", marker, name)).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" Select Profile [↑↓ Enter] ")
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .highlight_style(Style::default().add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");

    f.render_stateful_widget(list, chunks[0], &mut app.profile_state);

    // Description panel
    let selected_profile = [
        PowerProfile::PowerSaver,
        PowerProfile::Balanced,
        PowerProfile::Performance,
    ][app.selected_profile];

    let desc_text = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Selected: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{}", selected_profile),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![Span::styled(
            format!("  {}", selected_profile.description()),
            Style::default().fg(Color::White),
        )]),
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Press ENTER or SPACE to apply",
            Style::default().fg(Color::Yellow),
        )]),
    ];

    let desc_widget = Paragraph::new(desc_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" Profile Details "),
        )
        .wrap(Wrap { trim: true });
    f.render_widget(desc_widget, chunks[1]);
}

fn render_status_bar(f: &mut Frame, area: Rect, app: &App) {
    let (message, style) = if let Some((ref msg, is_error)) = app.status_message {
        (
            msg.clone(),
            if is_error {
                Style::default().fg(Color::Red)
            } else {
                Style::default().fg(Color::Green)
            },
        )
    } else {
        (
            "q: Quit | Tab: Switch tabs | ↑↓: Navigate | Enter: Select".to_string(),
            Style::default().fg(Color::DarkGray),
        )
    };

    let status = Paragraph::new(message)
        .style(style)
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::DarkGray)),
        );
    f.render_widget(status, area);
}
