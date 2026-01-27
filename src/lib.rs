//! # PowerSauce
//!
//! A modular Linux power management library that provides fine-grained control
//! over CPU performance and battery usage while integrating with the modern
//! Ubuntu power stack (power-profiles-daemon, amd_pstate).
//!
//! ## Modules
//!
//! - [`cpu_controller`] - CPU policy and governor state management
//! - [`battery_manager`] - Battery and AC status monitoring
//! - [`scheduler`] - Profile change orchestration with hysteresis
//! - [`profile`] - Power profile types and traits
//! - [`error`] - Unified error handling
//! - [`dbus`] - D-Bus integration for power-profiles-daemon

pub mod battery_manager;
pub mod config;
pub mod cpu_controller;
pub mod dbus;
pub mod error;
pub mod profile;
pub mod scheduler;

pub use battery_manager::BatteryManager;
pub use config::Config;
pub use cpu_controller::CpuController;
pub use error::{PowerSauceError, Result};
pub use profile::PowerProfile;
pub use scheduler::Scheduler;

use std::sync::Arc;

/// The main orchestrator that wires all power management components together.
///
/// `PowerSauce` provides a unified interface for querying system power state
/// and requesting profile changes through power-profiles-daemon.
///
/// # Example
///
/// ```no_run
/// use powersauce::PowerSauce;
///
/// #[tokio::main]
/// async fn main() -> powersauce::Result<()> {
///     let ps = PowerSauce::new().await?;
///     let status = ps.status().await?;
///     println!("{}", status);
///     Ok(())
/// }
/// ```
pub struct PowerSauce {
    /// CPU controller for policy and governor management
    cpu_controller: Arc<CpuController>,
    /// Battery manager for power supply status
    battery_manager: Arc<BatteryManager>,
    /// Scheduler for profile changes with hysteresis
    scheduler: Arc<Scheduler>,
}

impl PowerSauce {
    /// Creates a new PowerSauce orchestrator.
    ///
    /// Initializes all subcomponents and establishes D-Bus connection
    /// if power-profiles-daemon is available.
    pub async fn new() -> Result<Self> {
        let cpu_controller = Arc::new(CpuController::new()?);
        let battery_manager = Arc::new(BatteryManager::new()?);
        let scheduler = Arc::new(Scheduler::new().await?);

        Ok(Self {
            cpu_controller,
            battery_manager,
            scheduler,
        })
    }

    /// Returns a comprehensive system power status report.
    pub async fn status(&self) -> Result<SystemStatus> {
        let cpu_info = self.cpu_controller.get_info()?;
        let battery_info = self.battery_manager.get_info()?;
        let (current_profile, profile_error) = match self.scheduler.get_current_profile().await {
            Ok(profile) => (Some(profile), None),
            Err(err) if err.is_dbus_unavailable() => (None, Some(err.to_string())),
            Err(err) => return Err(err),
        };

        Ok(SystemStatus {
            cpu_info,
            battery_info,
            current_profile,
            profile_error,
        })
    }

    /// Requests a power profile change through power-profiles-daemon.
    ///
    /// Uses the scheduler to enforce hysteresis and prevent thrashing.
    pub async fn set_profile(&self, profile: PowerProfile) -> Result<()> {
        match self.scheduler.request_profile(profile).await {
            Ok(()) => Ok(()),
            Err(err) if err.is_dbus_unavailable() => {
                self.fallback_set_profile(profile).map_err(|fallback_err| {
                    PowerSauceError::NotSupported(format!(
                        "D-Bus unavailable ({}); sysfs fallback failed: {}",
                        err, fallback_err
                    ))
                })
            }
            Err(err) => Err(err),
        }
    }

    /// Returns the current power profile from power-profiles-daemon.
    pub async fn get_profile(&self) -> Result<PowerProfile> {
        self.scheduler.get_current_profile().await
    }

    /// Returns the current power profile if available.
    ///
    /// If the D-Bus daemon is unavailable, returns `Ok(None)` instead of failing.
    pub async fn try_get_profile(&self) -> Result<Option<PowerProfile>> {
        match self.scheduler.get_current_profile().await {
            Ok(profile) => Ok(Some(profile)),
            Err(err) if err.is_dbus_unavailable() => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Returns a reference to the CPU controller.
    pub fn cpu(&self) -> &CpuController {
        &self.cpu_controller
    }

    /// Returns a reference to the battery manager.
    pub fn battery(&self) -> &BatteryManager {
        &self.battery_manager
    }

    /// Returns a reference to the scheduler.
    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    fn fallback_set_profile(&self, profile: PowerProfile) -> Result<()> {
        let available = self.cpu_controller.available_governors();
        let governor = select_governor(profile, &available).ok_or_else(|| {
            PowerSauceError::NotSupported(
                "No suitable governor available for sysfs fallback".to_string(),
            )
        })?;
        self.cpu_controller.set_governor(governor)
    }
}

/// Comprehensive system power status.
#[derive(Debug, Clone)]
pub struct SystemStatus {
    /// CPU information and current state
    pub cpu_info: cpu_controller::CpuInfo,
    /// Battery and AC adapter information
    pub battery_info: battery_manager::BatteryInfo,
    /// Current power profile
    pub current_profile: Option<PowerProfile>,
    /// Reason profile is unavailable (if any)
    pub profile_error: Option<String>,
}

impl std::fmt::Display for SystemStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "╔══════════════════════════════════════════════════════╗"
        )?;
        writeln!(
            f,
            "║           PowerSauce System Status                   ║"
        )?;
        writeln!(
            f,
            "╠══════════════════════════════════════════════════════╣"
        )?;
        let profile_label = self
            .current_profile
            .map(|p| p.to_string())
            .unwrap_or_else(|| "unavailable".to_string());
        writeln!(f, "║ Power Profile: {:38} ║", profile_label)?;
        writeln!(
            f,
            "╠══════════════════════════════════════════════════════╣"
        )?;
        writeln!(
            f,
            "║ CPU Information                                      ║"
        )?;
        writeln!(
            f,
            "╟──────────────────────────────────────────────────────╢"
        )?;
        writeln!(
            f,
            "║   Driver:      {:38} ║",
            self.cpu_info.driver.as_deref().unwrap_or("unknown")
        )?;
        writeln!(
            f,
            "║   Governor:    {:38} ║",
            self.cpu_info.governor.as_deref().unwrap_or("unknown")
        )?;
        if let Some(cur) = self.cpu_info.cur_freq_mhz {
            writeln!(f, "║   Current:     {:34} MHz ║", cur)?;
        }
        if let Some(min) = self.cpu_info.min_freq_mhz {
            writeln!(f, "║   Min Freq:    {:34} MHz ║", min)?;
        }
        if let Some(max) = self.cpu_info.max_freq_mhz {
            writeln!(f, "║   Max Freq:    {:34} MHz ║", max)?;
        }
        if !self.cpu_info.available_governors.is_empty() {
            writeln!(
                f,
                "║   Governors:   {:38} ║",
                self.cpu_info.available_governors.join(", ")
            )?;
        }
        if let Some(epp) = &self.cpu_info.energy_perf_preference {
            writeln!(f, "║   EPP:         {:38} ║", epp)?;
        }
        if let Some(temp) = self.cpu_info.temp_c {
            writeln!(f, "║   Temperature: {:34.1} °C  ║", temp)?;
        }
        writeln!(
            f,
            "╠══════════════════════════════════════════════════════╣"
        )?;
        writeln!(
            f,
            "║ Battery Information                                  ║"
        )?;
        writeln!(
            f,
            "╟──────────────────────────────────────────────────────╢"
        )?;
        writeln!(
            f,
            "║   AC Online:   {:38} ║",
            if self.battery_info.ac_online {
                "Yes"
            } else {
                "No"
            }
        )?;
        if let Some(cap) = self.battery_info.capacity_percent {
            writeln!(f, "║   Capacity:    {:36} % ║", cap)?;
        }
        writeln!(
            f,
            "║   Status:      {:38} ║",
            format!("{}", self.battery_info.status)
        )?;
        if let Some(health) = &self.battery_info.health {
            writeln!(f, "║   Health:      {:38} ║", health)?;
        }
        if let Some(cycles) = self.battery_info.cycle_count {
            writeln!(f, "║   Cycles:      {:38} ║", cycles)?;
        }
        if let Some(power_uw) = self.battery_info.power_now {
            let watts = power_uw as f32 / 1_000_000.0;
            writeln!(f, "║   Power Draw:  {:34.2} W   ║", watts)?;
        }
        if let Some(v_uw) = self.battery_info.voltage_now {
            let volts = v_uw as f32 / 1_000_000.0;
            writeln!(f, "║   Voltage:     {:34.2} V   ║", volts)?;
        }
        writeln!(
            f,
            "╚══════════════════════════════════════════════════════╝"
        )?;
        if let Some(ref err) = self.profile_error {
            writeln!(f, "Note: power profile unavailable ({})", err)?;
        }
        Ok(())
    }
}

fn select_governor(profile: PowerProfile, available: &[String]) -> Option<&'static str> {
    let has = |name: &str| available.iter().any(|g| g == name);
    let preferred = profile.fallback_governor();
    if has(preferred) {
        return Some(preferred);
    }
    if has("powersave") {
        return Some("powersave");
    }
    if has("performance") {
        return Some("performance");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select_governor() {
        let available = vec!["powersave".to_string(), "performance".to_string()];
        assert_eq!(
            select_governor(PowerProfile::Performance, &available),
            Some("performance")
        );
        assert_eq!(
            select_governor(PowerProfile::PowerSaver, &available),
            Some("powersave")
        );
        assert_eq!(
            select_governor(PowerProfile::Balanced, &available),
            Some("powersave")
        );

        let only_perf = vec!["performance".to_string()];
        assert_eq!(
            select_governor(PowerProfile::Balanced, &only_perf),
            Some("performance")
        );
        assert_eq!(
            select_governor(PowerProfile::PowerSaver, &only_perf),
            Some("performance")
        );

        let none: Vec<String> = Vec::new();
        assert_eq!(select_governor(PowerProfile::Balanced, &none), None);
    }
}
