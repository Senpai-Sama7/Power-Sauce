# PowerSauce ⚡

![PowerSauce Logo](assets/logo.png)

[![Rust](https://img.shields.io/badge/rust-v1.75+-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![CI](https://github.com/Senpai-Sama7/Power-Sauce/actions/workflows/ci.yml/badge.svg)](https://github.com/Senpai-Sama7/Power-Sauce/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://www.linux.org)

**PowerSauce** is a premium, high-performance Linux power management suite designed to squeeze every drop of efficiency out of your mobile workstation. It provides a unified interface for frequency scaling, EPP policies, and battery health monitoring.

![PowerSauce Dashboard Concept](assets/dashboard.png)

---

## ✨ Features

- **🚀 Triple-Threat Interface**: Seamlessly switch between CLI, TUI, and a native GTK4/Adwaita GUI.
- **🔋 Intelligent Scheduling**: Automatic profile switching based on AC state with built-in hysteresis.
- **🌡️ Real-time Telemetry**: Monitor CPU temperature and Wattage draw with high-fidelity gauges.
- **⚡ EPP Fine-Tuning**: Precision control over `amd_pstate` Energy Performance Preference.
- **🧠 Hysteresis Engine**: Prevents rapid "flapping" of power states during transient loads.
- **🔔 Desktop Notifications**: Stay informed about profile changes and power events.
- **📦 Zero-Dependency Packaging**: Easy deployment via standalone AppImage or native `.deb` builds.

## Requirements

- **Core**: Ubuntu 25.10 (or compatible), Kernel 6.17+, `power-profiles-daemon`
- **TUI**: Terminal with UTF-8 support
- **GUI**: GTK4 runtime (`libgtk-4-1` or equivalent)
- **Development**: `build-essential`, `pkg-config`, `libgtk-4-dev`, `libgraphene-1.0-dev`

Note: The GUI build requires GTK4 development headers and Graphene (for GTK4); without them, `--features gui` will fail to compile.

## Installation

### Prerequisites

```bash
# Ubuntu/Debian
sudo apt update && sudo apt install build-essential pkg-config libgtk-4-dev libgraphene-1.0-dev
```

### Build from Source

```bash
# Clone the repository
git clone https://github.com/senpai-sama7/Power-Sauce.git
cd Power-Sauce

# Install with script (handles desktop integration)
./install.sh
```

## Usage

### GUI (Graphical User Interface)

Launch **PowerSauce** from your application menu, or run:

```bash
powersauce-gui
```

### TUI (Terminal User Interface)

Run the interactive terminal interface:

```bash
powersauce-tui
```

### Output

```bash
powersauce status
```

Output:

```text
╔══════════════════════════════════════════════════════╗
║           PowerSauce System Status                   ║
╠══════════════════════════════════════════════════════╣
║ Power Profile: balanced                              ║
╠══════════════════════════════════════════════════════╣
║ CPU Information                                      ║
╟──────────────────────────────────────────────────────╢
║   Driver:      amd-pstate-epp                        ║
║   Governor:    powersave                             ║
║   Temperature:                       42.5 °C         ║
║   Current:                           1400 MHz        ║
║   Min Freq:                           400 MHz        ║
║   Max Freq:                          4200 MHz        ║
║   Governors:   performance, powersave                ║
║   EPP:         balance_performance                   ║
╠══════════════════════════════════════════════════════╣
║ Battery Information                                  ║
╟──────────────────────────────────────────────────────╢
║   AC Online:   No                                    ║
║   Capacity:                           75 %           ║
║   Status:      Discharging                           ║
║   Power Draw:  12.45 W                               ║
║   Cycles:                             172            ║
╚══════════════════════════════════════════════════════╝
```

### Set Power Profile

```bash
powersauce set-profile balanced
powersauce set-profile performance
powersauce set-profile power-saver
```

### Help

```bash
powersauce help
```

### AppImage (Standalone Desktop App)

If you have Docker installed, you can create a standalone, 1-click launchable AppImage:

```bash
./package.sh
```

The resulting `.AppImage` will be placed in the `dist/` directory.

### Debian Package

Build a `.deb` package locally:

```bash
./packaging/build-deb.sh
```

The resulting `.deb` will be placed in the `dist/` directory.

## Power Profiles

| Profile | Description |
| --- | --- |
| `power-saver` | Maximum battery life, reduced CPU performance |
| `balanced` | Balance between performance and power consumption |
| `performance` | Maximum performance, higher power usage |

## Architecture

PowerSauce is designed as a modular library with multiple distinct frontends:

```text
src/
├── bin/
│   ├── gui.rs         # Native GTK4 GUI
│   └── tui.rs         # Interactive Terminal UI
├── main.rs            # CLI entry point
├── lib.rs             # PowerSauce orchestrator
├── config.rs          # Persistent JSON settings
├── cpu_controller.rs  # CPU policy and governor management
├── battery_manager.rs # Battery and AC status monitoring
├── scheduler.rs       # Profile changes with hysteresis
├── profile.rs         # Power profile types and traits
├── dbus.rs            # D-Bus integration for power-profiles-daemon
└── error.rs           # Unified error handling
```

### Core Components

1. **CpuController** - Reads CPU policy, governor, and frequency info from sysfs
2. **BatteryManager** - Reads battery/AC status from /sys/class/power_supply
3. **Config** - Manages persistent user preferences in `~/.config/powersauce/config.json`
4. **Scheduler** - Orchestrates profile changes with hysteresis and notifications
5. **PowerSauce** - Main orchestrator that wires all components together

### Extensibility

The `PowerController` trait in `profile.rs` allows adding new controllers:

```rust
pub trait PowerController {
    fn name(&self) -> &str;
    fn is_available(&self) -> bool;
    fn apply_profile(&mut self, profile: PowerProfile) -> Result<()>;
}
```

Future modules (GPU, fan control) can implement this trait for seamless integration.

## Data Sources

- **D-Bus**: power-profiles-daemon for profile management
- **sysfs**: `/sys/devices/system/cpu` for CPU info
- **sysfs**: `/sys/class/power_supply` for battery/AC status
- **sysfs**: `/sys/class/thermal` for temperature data

## Development

### Build

```bash
cargo build
```

### Test

```bash
cargo test
```

### Test Helpers

These environment variables are used by tests to simulate sysfs and D-Bus conditions:

- `POWERSAUCE_SYSFS_BASE`: Overrides CPU sysfs base path (default: `/sys/devices/system/cpu`).
- `POWERSAUCE_POWER_SUPPLY_BASE`: Overrides power supply sysfs base path (default: `/sys/class/power_supply`).
- `POWERSAUCE_DISABLE_DBUS`: Set to `1` to disable D-Bus communication.

### Release Build

```bash
cargo build --release
```

## License

MIT

## Contributing

Contributions are welcome! Please ensure:

- Code compiles with `cargo build`
- All tests pass with `cargo test`
- Public APIs have doc comments (`///`)
- Safe Rust only (no `unsafe` without justification)

## Community & Security

- Code of Conduct: `CODE_OF_CONDUCT.md`
- Security policy: `SECURITY.md`
