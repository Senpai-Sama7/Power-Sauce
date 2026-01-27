//! D-Bus integration for power-profiles-daemon.

use crate::error::{PowerSauceError, Result};
use crate::profile::PowerProfile;
use zbus::{proxy, Connection};

#[proxy(
    interface = "org.freedesktop.UPower.PowerProfiles",
    default_service = "org.freedesktop.UPower.PowerProfiles",
    default_path = "/org/freedesktop/UPower/PowerProfiles"
)]
trait PowerProfiles {
    #[zbus(property)]
    fn active_profile(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn set_active_profile(&self, profile: &str) -> zbus::Result<()>;

    #[zbus(property)]
    fn performance_inhibited(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn performance_degraded(&self) -> zbus::Result<String>;
}

/// Client for power-profiles-daemon D-Bus interface.
#[derive(Debug)]
pub struct PowerProfilesClient {
    connection: Connection,
}

impl PowerProfilesClient {
    /// Creates a new client.
    pub async fn new() -> Result<Self> {
        let connection = Connection::system().await?;
        let proxy = PowerProfilesProxy::new(&connection).await?;
        proxy.active_profile().await.map_err(|e| {
            PowerSauceError::DaemonUnavailable(format!(
                "power-profiles-daemon not responding: {}",
                e
            ))
        })?;
        Ok(Self { connection })
    }

    /// Returns the currently active power profile.
    pub async fn get_active_profile(&self) -> Result<PowerProfile> {
        let proxy = PowerProfilesProxy::new(&self.connection).await?;
        let profile_str = proxy.active_profile().await.map_err(|e| {
            PowerSauceError::DaemonUnavailable(format!("Failed to get profile: {}", e))
        })?;
        profile_str.parse()
    }

    /// Sets the active power profile.
    pub async fn set_active_profile(&self, profile: PowerProfile) -> Result<()> {
        let proxy = PowerProfilesProxy::new(&self.connection).await?;
        proxy
            .set_active_profile(profile.as_dbus_str())
            .await
            .map_err(|e| {
                PowerSauceError::DaemonUnavailable(format!("Failed to set profile: {}", e))
            })
    }

    /// Checks if daemon is available.
    pub async fn is_available() -> bool {
        if let Ok(conn) = Connection::system().await {
            if let Ok(proxy) = PowerProfilesProxy::new(&conn).await {
                return proxy.active_profile().await.is_ok();
            }
        }
        false
    }
}

/// Checks if power-profiles-daemon is available.
pub async fn is_daemon_available() -> bool {
    PowerProfilesClient::is_available().await
}
