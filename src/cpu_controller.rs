//! CPU Controller for inspecting and managing CPU policy and governor state.
//!
//! This module reads CPU information from sysfs, exposing amd_pstate details
//! and providing APIs for querying current policy and available governors.

use crate::error::{PowerSauceError, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Base path for CPU policy information in sysfs.
const CPU_SYSFS_BASE: &str = "/sys/devices/system/cpu";

/// The CPU controller manages CPU policy and governor state.
///
/// It reads from sysfs to provide information about:
/// - Current CPU governor
/// - Available governors
/// - CPU frequency information
/// - amd_pstate driver details
///
/// # Example
///
/// ```no_run
/// use powersauce::CpuController;
///
/// let controller = CpuController::new()?;
/// let info = controller.get_info()?;
/// println!("Governor: {:?}", info.governor);
/// # Ok::<(), powersauce::PowerSauceError>(())
/// ```
#[derive(Debug)]
pub struct CpuController {
    /// Base path for CPU sysfs (overrideable via env for tests)
    base_path: PathBuf,
    /// Path to the first CPU policy directory (cpu0 or cpufreq)
    policy_path: PathBuf,
    /// Whether amd_pstate driver is active
    is_amd_pstate: bool,
}

/// Comprehensive CPU information from sysfs.
#[derive(Debug, Clone)]
pub struct CpuInfo {
    /// Currently active CPU frequency scaling driver
    pub driver: Option<String>,
    /// Currently active CPU governor
    pub governor: Option<String>,
    /// List of available governors
    pub available_governors: Vec<String>,
    /// Current CPU frequency in MHz
    pub cur_freq_mhz: Option<u32>,
    /// Minimum CPU frequency in MHz
    pub min_freq_mhz: Option<u32>,
    /// Maximum CPU frequency in MHz
    pub max_freq_mhz: Option<u32>,
    /// Energy performance preference (amd_pstate/intel_pstate)
    pub energy_perf_preference: Option<String>,
    /// Available energy performance preferences
    pub available_epp: Vec<String>,
    /// Whether boost is enabled (if applicable)
    pub boost_enabled: Option<bool>,
    /// Number of online CPUs
    pub online_cpus: u32,
    /// CPU Temperature in Celsius
    pub temp_c: Option<f32>,
}

impl CpuController {
    /// Creates a new CPU controller.
    ///
    /// Discovers the appropriate sysfs paths and detects the CPU driver.
    pub fn new() -> Result<Self> {
        let base_path = Self::sysfs_base();
        let policy_path = Self::find_policy_path(&base_path)?;
        let is_amd_pstate = Self::detect_amd_pstate(&policy_path);

        Ok(Self {
            base_path,
            policy_path,
            is_amd_pstate,
        })
    }

    /// Returns comprehensive CPU information.
    pub fn get_info(&self) -> Result<CpuInfo> {
        Ok(CpuInfo {
            driver: self.read_driver(),
            governor: self.read_governor(),
            available_governors: self.read_available_governors(),
            cur_freq_mhz: self.read_cur_freq(),
            min_freq_mhz: self.read_min_freq(),
            max_freq_mhz: self.read_max_freq(),
            energy_perf_preference: self.read_epp(),
            available_epp: self.read_available_epp(),
            boost_enabled: self.read_boost(),
            online_cpus: self.count_online_cpus(),
            temp_c: self.read_temp(),
        })
    }

    /// Returns the current CPU governor.
    pub fn current_governor(&self) -> Option<String> {
        self.read_governor()
    }

    /// Returns all available governors.
    pub fn available_governors(&self) -> Vec<String> {
        self.read_available_governors()
    }

    /// Returns true if amd_pstate driver is active.
    pub fn is_amd_pstate(&self) -> bool {
        self.is_amd_pstate
    }

    /// Attempts to set the CPU governor via sysfs (requires permissions).
    ///
    /// Note: This is a fallback mechanism. Prefer using power-profiles-daemon
    /// for profile changes as it handles governor settings automatically.
    pub fn set_governor(&self, governor: &str) -> Result<()> {
        let available = self.read_available_governors();
        if !available.iter().any(|g| g == governor) {
            return Err(PowerSauceError::InvalidProfile(format!(
                "Governor '{}' not available. Available: {:?}",
                governor, available
            )));
        }

        let path = self.policy_path.join("scaling_governor");
        fs::write(&path, governor).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                PowerSauceError::NotSupported(
                    "Setting governor requires root privileges. Use power-profiles-daemon instead."
                        .to_string(),
                )
            } else {
                PowerSauceError::Io(e)
            }
        })
    }

    // === Private helper methods ===

    /// Finds the path to the first CPU policy.
    fn find_policy_path(base_path: &Path) -> Result<PathBuf> {
        // Try cpu0/cpufreq first (most common)
        let cpu0_path = base_path.join("cpu0/cpufreq");
        if cpu0_path.exists() {
            return Ok(cpu0_path);
        }

        // Try policy0
        let policy0_path = base_path.join("cpufreq/policy0");
        if policy0_path.exists() {
            return Ok(policy0_path);
        }

        // Scan for any policy directory
        let cpufreq_path = base_path.join("cpufreq");
        if cpufreq_path.exists() {
            if let Ok(entries) = fs::read_dir(&cpufreq_path) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if name.to_string_lossy().starts_with("policy") {
                        return Ok(entry.path());
                    }
                }
            }
        }

        Err(PowerSauceError::NoCpuPolicy)
    }

    /// Detects if amd_pstate driver is active.
    fn detect_amd_pstate(policy_path: &Path) -> bool {
        let driver_path = policy_path.join("scaling_driver");
        if let Ok(driver) = fs::read_to_string(&driver_path) {
            let driver = driver.trim();
            return driver == "amd-pstate" || driver == "amd-pstate-epp" || driver == "amd_pstate";
        }
        false
    }

    /// Reads a sysfs file and returns its trimmed content.
    fn read_sysfs(&self, filename: &str) -> Option<String> {
        let path = self.policy_path.join(filename);
        fs::read_to_string(&path).ok().map(|s| s.trim().to_string())
    }

    /// Reads a sysfs file as u32 (for frequencies in kHz).
    fn read_sysfs_u32(&self, filename: &str) -> Option<u32> {
        self.read_sysfs(filename)?.parse().ok()
    }

    fn read_driver(&self) -> Option<String> {
        self.read_sysfs("scaling_driver")
    }

    fn read_governor(&self) -> Option<String> {
        self.read_sysfs("scaling_governor")
    }

    fn read_available_governors(&self) -> Vec<String> {
        self.read_sysfs("scaling_available_governors")
            .map(|s| s.split_whitespace().map(String::from).collect())
            .unwrap_or_default()
    }

    fn read_cur_freq(&self) -> Option<u32> {
        self.read_sysfs_u32("scaling_cur_freq")
            .map(|khz| khz / 1000)
    }

    fn read_min_freq(&self) -> Option<u32> {
        self.read_sysfs_u32("scaling_min_freq")
            .map(|khz| khz / 1000)
    }

    fn read_max_freq(&self) -> Option<u32> {
        self.read_sysfs_u32("scaling_max_freq")
            .map(|khz| khz / 1000)
    }

    fn read_epp(&self) -> Option<String> {
        self.read_sysfs("energy_performance_preference")
    }

    fn read_available_epp(&self) -> Vec<String> {
        self.read_sysfs("energy_performance_available_preferences")
            .map(|s| s.split_whitespace().map(String::from).collect())
            .unwrap_or_default()
    }

    fn read_boost(&self) -> Option<bool> {
        // Global boost setting
        let boost_path = self.base_path.join("cpufreq/boost");
        if let Ok(content) = fs::read_to_string(&boost_path) {
            return Some(content.trim() == "1");
        }

        // amd_pstate boost
        let amd_boost = self.base_path.join("amd_pstate/cpb_boost");
        if let Ok(content) = fs::read_to_string(&amd_boost) {
            return Some(content.trim() == "1");
        }

        None
    }

    fn count_online_cpus(&self) -> u32 {
        let online_path = self.base_path.join("online");
        if let Ok(content) = fs::read_to_string(&online_path) {
            // Parse formats like "0-7" or "0,2,4,6"
            return Self::parse_cpu_list(&content);
        }

        // Fallback: count cpu directories
        let mut count = 0u32;
        if let Ok(entries) = fs::read_dir(&self.base_path) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with("cpu") && name_str[3..].chars().all(|c| c.is_ascii_digit())
                {
                    count += 1;
                }
            }
        }
        count
    }

    fn read_temp(&self) -> Option<f32> {
        let thermal_base = env::var("POWERSAUCE_THERMAL_BASE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/sys/class/thermal"));

        if let Ok(entries) = fs::read_dir(&thermal_base) {
            for entry in entries.flatten() {
                let path = entry.path();
                let type_path = path.join("type");
                if let Ok(thermal_type) = fs::read_to_string(&type_path) {
                    let t = thermal_type.trim();
                    // common x86 thermal zone names for package temperature
                    if t == "x86_pkg_temp" || t == "pkg_temp" || t == "acpitz" || t == "k10temp" {
                        let temp_path = path.join("temp");
                        if let Ok(temp_str) = fs::read_to_string(&temp_path) {
                            if let Ok(milli_c) = temp_str.trim().parse::<i32>() {
                                return Some(milli_c as f32 / 1000.0);
                            }
                        }
                    }
                }
            }
        }

        // Fallback to k10temp (AMD) specifically if zone discovery fails
        let k10_temp = PathBuf::from("/sys/class/hwmon/hwmon0/temp1_input");
        if k10_temp.exists() {
             if let Ok(temp_str) = fs::read_to_string(&k10_temp) {
                if let Ok(milli_c) = temp_str.trim().parse::<i32>() {
                    return Some(milli_c as f32 / 1000.0);
                }
             }
        }

        None
    }

    fn sysfs_base() -> PathBuf {
        env::var("POWERSAUCE_SYSFS_BASE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(CPU_SYSFS_BASE))
    }

    /// Parses a CPU list string like "0-7" or "0,2,4,6".
    fn parse_cpu_list(list: &str) -> u32 {
        let mut count = 0u32;
        for part in list.trim().split(',') {
            if let Some((start, end)) = part.split_once('-') {
                if let (Ok(s), Ok(e)) = (start.parse::<u32>(), end.parse::<u32>()) {
                    count += e - s + 1;
                }
            } else if part.parse::<u32>().is_ok() {
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cpu_list() {
        assert_eq!(CpuController::parse_cpu_list("0-7"), 8);
        assert_eq!(CpuController::parse_cpu_list("0,2,4,6"), 4);
        assert_eq!(CpuController::parse_cpu_list("0-3,8-11"), 8);
        assert_eq!(CpuController::parse_cpu_list("0"), 1);
    }
}
