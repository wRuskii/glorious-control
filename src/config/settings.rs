//! Preferences of the application itself.

use crate::{features::Invalid, notifications::battery_alerts::AlertSettings};
use log::LevelFilter;
use serde::{Deserialize, Serialize};
use std::{ops::RangeInclusive, time::Duration};

pub const CHECK_MINUTES: RangeInclusive<u16> = 1..=60;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Off,
    #[default]
    Warnings,
    Info,
    Debug,
}

impl LogLevel {
    pub const ALL: [Self; 4] = [Self::Off, Self::Warnings, Self::Info, Self::Debug];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Warnings => "Warnings",
            Self::Info => "Info",
            Self::Debug => "Debug",
        }
    }

    pub const fn filter(self) -> LevelFilter {
        match self {
            Self::Off => LevelFilter::Off,
            Self::Warnings => LevelFilter::Warn,
            Self::Info => LevelFilter::Info,
            Self::Debug => LevelFilter::Debug,
        }
    }
}

/// What this application last wrote to the mouse. The mouse cannot be asked for its settings,
/// so this is the closest thing to showing them.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Applied {
    pub profile: Option<String>,
    pub dpi: Option<u16>,
    pub polling_hz: Option<u16>,
    pub debounce_ms: Option<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub selected_profile: Option<String>,
    /// Closing the window leaves the battery monitor in the notification area.
    pub keep_running: bool,
    /// The user was told once that the program goes on after closing the window.
    pub keep_running_explained: bool,
    /// Start without opening the window.
    pub start_hidden: bool,
    pub battery_check_minutes: u16,
    pub log_level: LogLevel,
    pub battery_alerts: AlertSettings,
    pub applied: Applied,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            selected_profile: None,
            keep_running: true,
            keep_running_explained: false,
            start_hidden: false,
            battery_check_minutes: 5,
            log_level: LogLevel::default(),
            battery_alerts: AlertSettings::default(),
            applied: Applied::default(),
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), Invalid> {
        if !CHECK_MINUTES.contains(&self.battery_check_minutes) {
            return Err(Invalid(format!(
                "a battery check every {} min is outside {} to {}",
                self.battery_check_minutes,
                CHECK_MINUTES.start(),
                CHECK_MINUTES.end()
            )));
        }
        self.battery_alerts.validate()
    }

    pub fn battery_interval(&self) -> Duration {
        Duration::from_secs(60 * u64::from(self.battery_check_minutes))
    }
}
