//! Unified error handling for PowerSauce.
//!
//! This module provides a custom error type that covers all failure modes
//! in the application, from I/O errors to D-Bus failures.

use thiserror::Error;

/// The unified error type for all PowerSauce operations.
#[derive(Error, Debug)]
pub enum PowerSauceError {
    /// Generic I/O error (file read/write failures)
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// D-Bus communication error
    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::Error),

    /// power-profiles-daemon is not available
    #[error("power-profiles-daemon is not available: {0}")]
    DaemonUnavailable(String),

    /// Invalid power profile specified
    #[error("Invalid power profile: {0}")]
    InvalidProfile(String),

    /// Sysfs path not found or inaccessible
    #[error("Sysfs path not found: {0}")]
    SysfsNotFound(String),

    /// Failed to parse sysfs value
    #[error("Failed to parse sysfs value '{value}' for {path}: {reason}")]
    ParseError {
        path: String,
        value: String,
        reason: String,
    },

    /// Profile change was throttled by hysteresis
    #[error("Profile change throttled: last change was {0} seconds ago (minimum: {1}s)")]
    Throttled(u64, u64),

    /// No battery found on the system
    #[error("No battery found on the system")]
    NoBattery,

    /// No CPU policy found
    #[error("No CPU policy found")]
    NoCpuPolicy,

    /// Operation not supported
    #[error("Operation not supported: {0}")]
    NotSupported(String),
}

/// A specialized Result type for PowerSauce operations.
pub type Result<T> = std::result::Result<T, PowerSauceError>;

impl PowerSauceError {
    /// Returns true if this error indicates D-Bus is unavailable.
    pub fn is_dbus_unavailable(&self) -> bool {
        matches!(self, Self::DaemonUnavailable(_) | Self::DBus(_))
    }

    /// Returns an appropriate exit code for CLI usage.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidProfile(_) => 2,
            Self::DaemonUnavailable(_) => 3,
            Self::Throttled(_, _) => 4,
            Self::NoBattery => 5,
            Self::NoCpuPolicy => 6,
            Self::NotSupported(_) => 7,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = PowerSauceError::InvalidProfile("turbo".to_string());
        assert!(err.to_string().contains("turbo"));
    }

    #[test]
    fn test_exit_codes() {
        assert_eq!(
            PowerSauceError::InvalidProfile("x".to_string()).exit_code(),
            2
        );
        assert_eq!(
            PowerSauceError::DaemonUnavailable("x".to_string()).exit_code(),
            3
        );
    }

    #[test]
    fn test_is_dbus_unavailable() {
        let err = PowerSauceError::DaemonUnavailable("test".to_string());
        assert!(err.is_dbus_unavailable());

        let err = PowerSauceError::NoBattery;
        assert!(!err.is_dbus_unavailable());
    }
}
