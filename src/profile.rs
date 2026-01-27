//! Power profile types and extensibility traits.
//!
//! This module defines the core `PowerProfile` enum and traits that allow
//! future modules (GPU, thermal, etc.) to integrate with the power management
//! system.

use crate::error::{PowerSauceError, Result};
use std::fmt;
use std::str::FromStr;

/// Represents the available power profiles supported by power-profiles-daemon.
///
/// These profiles correspond directly to the profiles exposed by the
/// power-profiles-daemon D-Bus interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerProfile {
    /// Maximum power saving, reduced performance
    PowerSaver,
    /// Balanced power/performance trade-off (default)
    Balanced,
    /// Maximum performance, higher power consumption
    Performance,
}

impl PowerProfile {
    /// Returns the D-Bus string representation of this profile.
    pub fn as_dbus_str(&self) -> &'static str {
        match self {
            Self::PowerSaver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    /// Returns all available profiles.
    pub fn all() -> &'static [PowerProfile] {
        &[Self::PowerSaver, Self::Balanced, Self::Performance]
    }

    /// Returns a human-readable description of this profile.
    pub fn description(&self) -> &'static str {
        match self {
            Self::PowerSaver => "Maximum battery life, reduced CPU performance",
            Self::Balanced => "Balance between performance and power consumption",
            Self::Performance => "Maximum performance, higher power consumption",
        }
    }

    /// Returns a best-effort CPU governor for sysfs fallback.
    pub fn fallback_governor(&self) -> &'static str {
        match self {
            Self::PowerSaver => "powersave",
            Self::Balanced => "powersave",
            Self::Performance => "performance",
        }
    }

    /// Suggests an appropriate profile based on battery state.
    pub fn recommend(ac_online: bool, battery_percent: Option<u8>) -> Self {
        match (ac_online, battery_percent) {
            (true, _) => Self::Balanced,
            (false, Some(pct)) if pct < 20 => Self::PowerSaver,
            (false, Some(pct)) if pct < 50 => Self::Balanced,
            (false, Some(_)) => Self::Balanced,
            (false, None) => Self::PowerSaver,
        }
    }
}

impl fmt::Display for PowerProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_dbus_str())
    }
}

impl FromStr for PowerProfile {
    type Err = PowerSauceError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_lowercase().as_str() {
            "power-saver" | "powersaver" | "power_saver" => Ok(Self::PowerSaver),
            "balanced" => Ok(Self::Balanced),
            "performance" => Ok(Self::Performance),
            other => Err(PowerSauceError::InvalidProfile(other.to_string())),
        }
    }
}

/// A trait for power management controllers.
///
/// This trait provides a common interface for components that can
/// participate in power management, allowing for future extensibility.
///
/// # Example
///
/// ```ignore
/// struct GpuController { /* ... */ }
///
/// impl PowerController for GpuController {
///     fn name(&self) -> &str { "GPU" }
///     fn is_available(&self) -> bool { true }
///     fn apply_profile(&mut self, profile: PowerProfile) -> Result<()> {
///         // Apply GPU-specific power settings
///         Ok(())
///     }
/// }
/// ```
pub trait PowerController {
    /// Returns the name of this controller.
    fn name(&self) -> &str;

    /// Returns true if this controller is available on the current system.
    fn is_available(&self) -> bool;

    /// Applies the given power profile to this controller.
    fn apply_profile(&mut self, profile: PowerProfile) -> Result<()>;

    /// Returns the current effective profile for this controller, if known.
    fn current_profile(&self) -> Option<PowerProfile> {
        None
    }
}

/// Represents a recommendation from a controller for a profile change.
#[derive(Debug, Clone)]
pub struct ProfileRecommendation {
    /// The source controller making the recommendation
    pub source: String,
    /// The recommended profile
    pub profile: PowerProfile,
    /// Reason for the recommendation
    pub reason: String,
    /// Priority (higher = more urgent)
    pub priority: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_from_str() {
        assert_eq!(
            PowerProfile::from_str("power-saver").unwrap(),
            PowerProfile::PowerSaver
        );
        assert_eq!(
            PowerProfile::from_str("balanced").unwrap(),
            PowerProfile::Balanced
        );
        assert_eq!(
            PowerProfile::from_str("performance").unwrap(),
            PowerProfile::Performance
        );
        assert_eq!(
            PowerProfile::from_str("BALANCED").unwrap(),
            PowerProfile::Balanced
        );
        assert!(PowerProfile::from_str("invalid").is_err());
    }

    #[test]
    fn test_profile_display() {
        assert_eq!(format!("{}", PowerProfile::PowerSaver), "power-saver");
        assert_eq!(format!("{}", PowerProfile::Balanced), "balanced");
        assert_eq!(format!("{}", PowerProfile::Performance), "performance");
    }

    #[test]
    fn test_profile_dbus_str() {
        assert_eq!(PowerProfile::PowerSaver.as_dbus_str(), "power-saver");
        assert_eq!(PowerProfile::Balanced.as_dbus_str(), "balanced");
        assert_eq!(PowerProfile::Performance.as_dbus_str(), "performance");
    }

    #[test]
    fn test_recommend() {
        // On AC: balanced
        assert_eq!(
            PowerProfile::recommend(true, Some(50)),
            PowerProfile::Balanced
        );

        // Low battery: power saver
        assert_eq!(
            PowerProfile::recommend(false, Some(15)),
            PowerProfile::PowerSaver
        );

        // Mid battery: balanced
        assert_eq!(
            PowerProfile::recommend(false, Some(40)),
            PowerProfile::Balanced
        );

        // Unknown battery on battery: conservative
        assert_eq!(
            PowerProfile::recommend(false, None),
            PowerProfile::PowerSaver
        );
    }

    #[test]
    fn test_all_profiles() {
        let all = PowerProfile::all();
        assert_eq!(all.len(), 3);
        assert!(all.contains(&PowerProfile::PowerSaver));
        assert!(all.contains(&PowerProfile::Balanced));
        assert!(all.contains(&PowerProfile::Performance));
    }
}
