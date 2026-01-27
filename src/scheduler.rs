//! Scheduler for profile changes with hysteresis.
//!
//! Orchestrates CPU and battery controllers, enforcing debounce
//! to prevent profile thrashing.

use crate::dbus::PowerProfilesClient;
use crate::error::{PowerSauceError, Result};
use crate::profile::PowerProfile;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config::Config;
use std::process::Command;

/// The scheduler manages profile changes with hysteresis.
pub struct Scheduler {
    /// D-Bus client for power-profiles-daemon
    client: Option<SchedulerClient>,
    /// Last profile change timestamp
    last_change: Mutex<Option<Instant>>,
    /// Last applied profile
    last_profile: Mutex<Option<PowerProfile>>,
    /// Hysteresis duration
    hysteresis: Duration,
    /// Configuration
    config: Config,
}

impl std::fmt::Debug for Scheduler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scheduler")
            .field("has_client", &self.client.is_some())
            .field("hysteresis", &self.hysteresis)
            .finish()
    }
}

#[derive(Debug)]
enum SchedulerClient {
    Real(PowerProfilesClient),
    #[cfg(test)]
    Mock(MockClient),
}

impl SchedulerClient {
    async fn get_active_profile(&self) -> Result<PowerProfile> {
        match self {
            SchedulerClient::Real(client) => client.get_active_profile().await,
            #[cfg(test)]
            SchedulerClient::Mock(client) => Ok(client.get_active_profile()),
        }
    }

    async fn set_active_profile(&self, profile: PowerProfile) -> Result<()> {
        match self {
            SchedulerClient::Real(client) => client.set_active_profile(profile).await,
            #[cfg(test)]
            SchedulerClient::Mock(client) => {
                client.set_active_profile(profile);
                Ok(())
            }
        }
    }
}

impl Scheduler {
    /// Creates a new scheduler with D-Bus connection.
    pub async fn new() -> Result<Self> {
        let client = if std::env::var("POWERSAUCE_DISABLE_DBUS").ok().as_deref() == Some("1") {
            None
        } else {
            match PowerProfilesClient::new().await {
                Ok(c) => Some(SchedulerClient::Real(c)),
                Err(_) => None,
            }
        };

        let config = Config::load();
        let hysteresis = Duration::from_secs(config.hysteresis_secs);

        Ok(Self {
            client,
            last_change: Mutex::new(None),
            last_profile: Mutex::new(None),
            hysteresis,
            config,
        })
    }

    /// Creates a scheduler with custom hysteresis.
    pub async fn with_hysteresis(seconds: u64) -> Result<Self> {
        let mut scheduler = Self::new().await?;
        scheduler.hysteresis = Duration::from_secs(seconds);
        Ok(scheduler)
    }

    /// Returns the current power profile.
    pub async fn get_current_profile(&self) -> Result<PowerProfile> {
        if let Some(ref client) = self.client {
            client.get_active_profile().await
        } else {
            Err(PowerSauceError::DaemonUnavailable(
                "power-profiles-daemon not available".to_string(),
            ))
        }
    }

    /// Requests a profile change with hysteresis enforcement.
    pub async fn request_profile(&self, profile: PowerProfile) -> Result<()> {
        // Check if D-Bus is available
        let client = self.client.as_ref().ok_or_else(|| {
            PowerSauceError::DaemonUnavailable("power-profiles-daemon not available".to_string())
        })?;

        // Check hysteresis
        {
            let last_change = self.last_change.lock().map_err(|_| {
                PowerSauceError::NotSupported("Scheduler state lock poisoned".to_string())
            })?;
            if let Some(last) = *last_change {
                let elapsed = last.elapsed();
                if elapsed < self.hysteresis {
                    return Err(PowerSauceError::Throttled(
                        elapsed.as_secs(),
                        self.hysteresis.as_secs(),
                    ));
                }
            }
        }

        // Check if already at target profile (idempotent)
        let already_requested = {
            let last_profile = self.last_profile.lock().map_err(|_| {
                PowerSauceError::NotSupported("Scheduler state lock poisoned".to_string())
            })?;
            *last_profile == Some(profile)
        };
        if already_requested {
            let current = client.get_active_profile().await?;
            if current == profile {
                return Ok(());
            }
        }

        // Apply the profile change
        client.set_active_profile(profile).await?;

        // Send notification if enabled
        if self.config.notifications {
            let icon = match profile {
                PowerProfile::PowerSaver => "battery-low",
                PowerProfile::Balanced => "battery-good",
                PowerProfile::Performance => "battery-full",
            };
            let _ = Command::new("notify-send")
                .arg("-a")
                .arg("PowerSauce")
                .arg("-i")
                .arg(icon)
                .arg("Power Profile Changed")
                .arg(format!("Switched to {}", profile))
                .spawn();
        }

        // Update state
        {
            let mut last_change = self.last_change.lock().map_err(|_| {
                PowerSauceError::NotSupported("Scheduler state lock poisoned".to_string())
            })?;
            *last_change = Some(Instant::now());
        }
        {
            let mut last_profile = self.last_profile.lock().map_err(|_| {
                PowerSauceError::NotSupported("Scheduler state lock poisoned".to_string())
            })?;
            *last_profile = Some(profile);
        }

        Ok(())
    }

    /// Performs automatic profile switching based on configuration and system status.
    pub async fn check_auto_switch(&self, status: &crate::SystemStatus) -> Result<()> {
        if !self.config.auto_scheduler {
            return Ok(());
        }

        let current = self.get_current_profile().await?;

        // 1. Battery Protection (Switch to Power Saver if low)
        if let Some(capacity) = status.battery_info.capacity_percent {
            if capacity <= self.config.power_saver_threshold && current != PowerProfile::PowerSaver && !status.battery_info.ac_online {
                return self.request_profile(PowerProfile::PowerSaver).await;
            }
        }

        // 2. Thermal Protection (Throttling from Performance if too hot)
        if let Some(temp) = status.cpu_info.temp_c {
            if temp >= self.config.performance_temp_limit && current == PowerProfile::Performance {
                return self.request_profile(PowerProfile::Balanced).await;
            }
        }

        Ok(())
    }

    /// Returns true if D-Bus daemon is available.
    pub fn is_dbus_available(&self) -> bool {
        self.client.is_some()
    }

    /// Resets the hysteresis timer (for testing).
    pub fn reset_hysteresis(&self) {
        if let Ok(mut last_change) = self.last_change.lock() {
            *last_change = None;
        }
    }
}

#[cfg(test)]
#[derive(Debug)]
struct MockClient {
    current: Mutex<PowerProfile>,
    set_calls: std::sync::atomic::AtomicU32,
}

#[cfg(test)]
impl MockClient {
    fn new(initial: PowerProfile) -> Self {
        Self {
            current: Mutex::new(initial),
            set_calls: std::sync::atomic::AtomicU32::new(0),
        }
    }

    fn get_active_profile(&self) -> PowerProfile {
        *self.current.lock().unwrap()
    }

    fn set_active_profile(&self, profile: PowerProfile) {
        if let Ok(mut guard) = self.current.lock() {
            *guard = profile;
            self.set_calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn set_call_count(&self) -> u32 {
        self.set_calls.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[cfg(test)]
impl Scheduler {
    fn new_with_mock(initial: PowerProfile, hysteresis: Duration) -> Self {
        Self {
            client: Some(SchedulerClient::Mock(MockClient::new(initial))),
            last_change: Mutex::new(None),
            last_profile: Mutex::new(None),
            hysteresis,
            config: Config::default(),
        }
    }

    fn mock_set_calls(&self) -> u32 {
        match self.client {
            Some(SchedulerClient::Mock(ref client)) => client.set_call_count(),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_hysteresis_throttles() {
        let scheduler = Scheduler::new_with_mock(PowerProfile::Balanced, Duration::from_secs(60));

        scheduler
            .request_profile(PowerProfile::Performance)
            .await
            .unwrap();
        let err = scheduler
            .request_profile(PowerProfile::PowerSaver)
            .await
            .unwrap_err();

        assert!(matches!(err, PowerSauceError::Throttled(_, _)));
    }

    #[tokio::test]
    async fn test_idempotent_profile_set() {
        let scheduler = Scheduler::new_with_mock(PowerProfile::Balanced, Duration::from_secs(0));

        scheduler
            .request_profile(PowerProfile::Balanced)
            .await
            .unwrap();
        let calls_after_first = scheduler.mock_set_calls();

        scheduler
            .request_profile(PowerProfile::Balanced)
            .await
            .unwrap();
        let calls_after_second = scheduler.mock_set_calls();

        assert_eq!(calls_after_first, 1);
        assert_eq!(calls_after_second, 1);
    }
}
