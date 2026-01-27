//! Battery Manager for reading battery and AC status from sysfs.
//!
//! This module reads power supply information from `/sys/class/power_supply`,
//! providing battery capacity, health, charging status, and AC adapter state.

use crate::error::Result;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Base path for power supply information in sysfs.
const POWER_SUPPLY_PATH: &str = "/sys/class/power_supply";

/// The battery manager reads power supply status from sysfs.
///
/// It provides information about:
/// - Battery capacity and health
/// - Charging status
/// - AC adapter connection
/// - Cycle count and other metadata
///
/// # Example
///
/// ```no_run
/// use powersauce::BatteryManager;
///
/// let manager = BatteryManager::new()?;
/// let info = manager.get_info()?;
/// println!("Battery: {}%", info.capacity_percent.unwrap_or(0));
/// println!("AC Online: {}", info.ac_online);
/// # Ok::<(), powersauce::PowerSauceError>(())
/// ```
#[derive(Debug)]
pub struct BatteryManager {
    /// Path to the battery device in sysfs
    battery_path: Option<PathBuf>,
    /// Paths to AC adapter devices
    ac_paths: Vec<PathBuf>,
}

/// Comprehensive battery and power supply information.
#[derive(Debug, Clone)]
pub struct BatteryInfo {
    /// Whether AC power is connected
    pub ac_online: bool,
    /// Battery capacity as percentage (0-100)
    pub capacity_percent: Option<u8>,
    /// Current battery status
    pub status: BatteryStatus,
    /// Battery health status
    pub health: Option<String>,
    /// Battery technology (Li-ion, etc.)
    pub technology: Option<String>,
    /// Number of charge/discharge cycles
    pub cycle_count: Option<u32>,
    /// Current energy in µWh
    pub energy_now: Option<u64>,
    /// Full capacity energy in µWh
    pub energy_full: Option<u64>,
    /// Design capacity energy in µWh
    pub energy_full_design: Option<u64>,
    /// Current power draw in µW
    pub power_now: Option<u64>,
    /// Current voltage in µV
    pub voltage_now: Option<u64>,
    /// Estimated time remaining in minutes (if discharging)
    pub time_to_empty_min: Option<u32>,
    /// Estimated time to full in minutes (if charging)
    pub time_to_full_min: Option<u32>,
}

/// Battery charging/discharging status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryStatus {
    /// Battery is charging
    Charging,
    /// Battery is discharging
    Discharging,
    /// Battery is full
    Full,
    /// Battery is not charging (e.g., threshold reached)
    NotCharging,
    /// Status is unknown
    Unknown,
}

impl fmt::Display for BatteryStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Charging => write!(f, "Charging"),
            Self::Discharging => write!(f, "Discharging"),
            Self::Full => write!(f, "Full"),
            Self::NotCharging => write!(f, "Not Charging"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

impl BatteryManager {
    /// Creates a new battery manager.
    ///
    /// Discovers available battery and AC adapter devices in sysfs.
    /// Returns Ok even if no battery is found (desktop systems).
    pub fn new() -> Result<Self> {
        let battery_path = Self::find_battery();
        let ac_paths = Self::find_ac_adapters();

        Ok(Self {
            battery_path,
            ac_paths,
        })
    }

    #[cfg(test)]
    fn new_for_test(battery_path: Option<PathBuf>, ac_paths: Vec<PathBuf>) -> Self {
        Self {
            battery_path,
            ac_paths,
        }
    }

    /// Returns comprehensive battery and power supply information.
    pub fn get_info(&self) -> Result<BatteryInfo> {
        let ac_online = self.is_ac_online();

        let (
            capacity_percent,
            status,
            health,
            technology,
            cycle_count,
            energy_now,
            energy_full,
            energy_full_design,
            power_now,
            voltage_now,
        ) = if let Some(ref path) = self.battery_path {
            (
                Self::read_u32(path, "capacity").map(|v| v.min(100) as u8),
                Self::read_status(path),
                Self::read_string(path, "health"),
                Self::read_string(path, "technology"),
                Self::read_u32(path, "cycle_count"),
                Self::read_u64(path, "energy_now").or_else(|| Self::read_u64(path, "charge_now")),
                Self::read_u64(path, "energy_full").or_else(|| Self::read_u64(path, "charge_full")),
                Self::read_u64(path, "energy_full_design")
                    .or_else(|| Self::read_u64(path, "charge_full_design")),
                {
                    let p_now = Self::read_u64(path, "power_now");
                    let c_now = Self::read_u64(path, "current_now");
                    let v_now = Self::read_u64(path, "voltage_now");
                    
                    match (p_now, c_now, v_now) {
                        (Some(p), _, _) => Some(p),
                        (None, Some(c), Some(v)) => Some((c * v) / 1_000_000), // µA * µV / 1_000_000 = µW
                        _ => None,
                    }
                },
                Self::read_u64(path, "voltage_now"),
            )
        } else {
            (
                None,
                BatteryStatus::Unknown,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
        };

        // Calculate time estimates
        let time_to_empty_min = Self::calculate_time_to_empty(energy_now, power_now, status);
        let time_to_full_min =
            Self::calculate_time_to_full(energy_now, energy_full, power_now, status);

        Ok(BatteryInfo {
            ac_online,
            capacity_percent,
            status,
            health,
            technology,
            cycle_count,
            energy_now,
            energy_full,
            energy_full_design,
            power_now,
            voltage_now,
            time_to_empty_min,
            time_to_full_min,
        })
    }

    /// Returns true if AC power is connected.
    pub fn is_ac_online(&self) -> bool {
        for path in &self.ac_paths {
            if let Some(online) = Self::read_u32(path, "online") {
                if online == 1 {
                    return true;
                }
            }
        }
        false
    }

    /// Returns the current battery capacity as a percentage.
    pub fn capacity(&self) -> Option<u8> {
        self.battery_path
            .as_ref()
            .and_then(|path| Self::read_u32(path, "capacity").map(|v| v.min(100) as u8))
    }

    /// Returns true if a battery is present.
    pub fn has_battery(&self) -> bool {
        self.battery_path.is_some()
    }

    /// Returns battery health as a percentage of design capacity.
    pub fn health_percent(&self) -> Option<u8> {
        let path = self.battery_path.as_ref()?;
        let full =
            Self::read_u64(path, "energy_full").or_else(|| Self::read_u64(path, "charge_full"))?;
        let design = Self::read_u64(path, "energy_full_design")
            .or_else(|| Self::read_u64(path, "charge_full_design"))?;

        if design > 0 {
            Some(((full * 100) / design).min(100) as u8)
        } else {
            None
        }
    }

    // === Private helper methods ===

    /// Finds the first battery device in sysfs.
    fn find_battery() -> Option<PathBuf> {
        let base_path = Self::sysfs_base();
        let power_supply = Path::new(&base_path);
        if !power_supply.exists() {
            return None;
        }

        if let Ok(entries) = fs::read_dir(power_supply) {
            for entry in entries.flatten() {
                let path = entry.path();
                let type_path = path.join("type");
                if let Ok(ptype) = fs::read_to_string(&type_path) {
                    if ptype.trim().eq_ignore_ascii_case("battery") {
                        // Verify it's a real battery (not a peripheral)
                        if path.join("capacity").exists() || path.join("energy_now").exists() {
                            return Some(path);
                        }
                    }
                }
            }
        }
        None
    }

    /// Finds all AC adapter devices in sysfs.
    fn find_ac_adapters() -> Vec<PathBuf> {
        let mut adapters = Vec::new();
        let base_path = Self::sysfs_base();
        let power_supply = Path::new(&base_path);

        if !power_supply.exists() {
            return adapters;
        }

        if let Ok(entries) = fs::read_dir(power_supply) {
            for entry in entries.flatten() {
                let path = entry.path();
                let type_path = path.join("type");
                if let Ok(ptype) = fs::read_to_string(&type_path) {
                    let ptype = ptype.trim().to_lowercase();
                    if ptype == "mains" || ptype == "usb" {
                        adapters.push(path);
                    }
                }
            }
        }
        adapters
    }

    fn sysfs_base() -> String {
        std::env::var("POWERSAUCE_POWER_SUPPLY_BASE")
            .unwrap_or_else(|_| POWER_SUPPLY_PATH.to_string())
    }

    /// Reads a string value from a sysfs file.
    fn read_string(base: &Path, filename: &str) -> Option<String> {
        let path = base.join(filename);
        fs::read_to_string(&path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Reads a u32 value from a sysfs file.
    fn read_u32(base: &Path, filename: &str) -> Option<u32> {
        Self::read_string(base, filename)?.parse().ok()
    }

    /// Reads a u64 value from a sysfs file.
    fn read_u64(base: &Path, filename: &str) -> Option<u64> {
        Self::read_string(base, filename)?.parse().ok()
    }

    /// Reads and parses the battery status.
    fn read_status(path: &Path) -> BatteryStatus {
        match Self::read_string(path, "status") {
            Some(s) => match s.to_lowercase().as_str() {
                "charging" => BatteryStatus::Charging,
                "discharging" => BatteryStatus::Discharging,
                "full" => BatteryStatus::Full,
                "not charging" => BatteryStatus::NotCharging,
                _ => BatteryStatus::Unknown,
            },
            None => BatteryStatus::Unknown,
        }
    }

    /// Calculates estimated time to empty in minutes.
    fn calculate_time_to_empty(
        energy_now: Option<u64>,
        power_now: Option<u64>,
        status: BatteryStatus,
    ) -> Option<u32> {
        if status != BatteryStatus::Discharging {
            return None;
        }
        let energy = energy_now?;
        let power = power_now?;
        if power == 0 {
            return None;
        }
        // (energy_now / power_now) gives hours, multiply by 60 for minutes
        Some(((energy * 60) / power) as u32)
    }

    /// Calculates estimated time to full in minutes.
    fn calculate_time_to_full(
        energy_now: Option<u64>,
        energy_full: Option<u64>,
        power_now: Option<u64>,
        status: BatteryStatus,
    ) -> Option<u32> {
        if status != BatteryStatus::Charging {
            return None;
        }
        let now = energy_now?;
        let full = energy_full?;
        let power = power_now?;
        if power == 0 || now >= full {
            return None;
        }
        let remaining = full - now;
        Some(((remaining * 60) / power) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_battery_status_display() {
        assert_eq!(format!("{}", BatteryStatus::Charging), "Charging");
        assert_eq!(format!("{}", BatteryStatus::Discharging), "Discharging");
        assert_eq!(format!("{}", BatteryStatus::Full), "Full");
    }

    #[test]
    fn test_time_to_empty_calculation() {
        // 50Wh remaining, 10W draw = 5 hours = 300 minutes
        let time = BatteryManager::calculate_time_to_empty(
            Some(50_000_000), // 50 Wh in µWh
            Some(10_000_000), // 10 W in µW
            BatteryStatus::Discharging,
        );
        assert_eq!(time, Some(300));

        // Not discharging = no estimate
        let time = BatteryManager::calculate_time_to_empty(
            Some(50_000_000),
            Some(10_000_000),
            BatteryStatus::Charging,
        );
        assert_eq!(time, None);
    }

    #[test]
    fn test_time_to_full_calculation() {
        // 40Wh now, 60Wh full, 20W charging = 1 hour = 60 minutes
        let time = BatteryManager::calculate_time_to_full(
            Some(40_000_000), // 40 Wh in µWh
            Some(60_000_000), // 60 Wh in µWh
            Some(20_000_000), // 20 W in µW
            BatteryStatus::Charging,
        );
        assert_eq!(time, Some(60));
    }

    #[test]
    fn test_get_info_from_sysfs_paths() {
        let dir = tempdir().expect("tempdir");
        let battery = dir.path().join("BAT0");
        let ac = dir.path().join("AC");
        fs::create_dir_all(&battery).unwrap();
        fs::create_dir_all(&ac).unwrap();

        fs::write(battery.join("capacity"), "77\n").unwrap();
        fs::write(battery.join("status"), "Charging\n").unwrap();
        fs::write(battery.join("energy_now"), "40000000\n").unwrap();
        fs::write(battery.join("energy_full"), "60000000\n").unwrap();
        fs::write(battery.join("power_now"), "20000000\n").unwrap();
        fs::write(ac.join("online"), "1\n").unwrap();

        let manager = BatteryManager::new_for_test(Some(battery), vec![ac]);
        let info = manager.get_info().unwrap();

        assert_eq!(info.ac_online, true);
        assert_eq!(info.capacity_percent, Some(77));
        assert_eq!(info.status, BatteryStatus::Charging);
        assert_eq!(info.time_to_full_min, Some(60));
    }
}
