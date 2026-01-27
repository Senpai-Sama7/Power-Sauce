use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::error::Result;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default = "default_auto_scheduler")]
    pub auto_scheduler: bool,
    #[serde(default = "default_hysteresis")]
    pub hysteresis_secs: u64,
    #[serde(default = "default_temp_limit")]
    pub performance_temp_limit: f32,
    #[serde(default = "default_battery_threshold")]
    pub power_saver_threshold: u8,
    #[serde(default = "default_notifications")]
    pub notifications: bool,
}

fn default_auto_scheduler() -> bool { true }
fn default_hysteresis() -> u64 { 30 }
fn default_temp_limit() -> f32 { 85.0 }
fn default_battery_threshold() -> u8 { 20 }
fn default_notifications() -> bool { true }

impl Default for Config {
    fn default() -> Self {
        Self {
            auto_scheduler: default_auto_scheduler(),
            hysteresis_secs: default_hysteresis(),
            performance_temp_limit: default_temp_limit(),
            power_saver_threshold: default_battery_threshold(),
            notifications: default_notifications(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = Self::get_path();
        if let Ok(content) = fs::read_to_string(&path) {
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            Self::default()
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::get_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self).map_err(|e| {
            crate::error::PowerSauceError::NotSupported(format!("Failed to serialize config: {}", e))
        })?;
        fs::write(path, content)?;
        Ok(())
    }

    fn get_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".config/powersauce/config.json")
    }
}
