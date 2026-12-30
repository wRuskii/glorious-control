//! Low-battery notifications.

use crate::features::{
    Invalid,
    battery::{Charge, Reading},
};
use serde::{Deserialize, Serialize};
use std::{
    ops::RangeInclusive,
    time::{Duration, Instant},
};

pub const THRESHOLD: RangeInclusive<u8> = 1..=50;
pub const COOLDOWN_MINUTES: RangeInclusive<u16> = 5..=1440;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AlertSettings {
    pub enabled: bool,
    pub low_percent: u8,
    pub critical_percent: u8,
    /// Shortest time between two notifications of the same kind.
    pub cooldown_minutes: u16,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self { enabled: true, low_percent: 20, critical_percent: 10, cooldown_minutes: 120 }
    }
}

impl AlertSettings {
    pub fn validate(&self) -> Result<(), Invalid> {
        if !THRESHOLD.contains(&self.low_percent) || !THRESHOLD.contains(&self.critical_percent) {
            return Err(Invalid("a battery threshold is outside 1 to 50 %".into()));
        }
        if self.critical_percent >= self.low_percent {
            return Err(Invalid("the critical battery threshold is not below the low one".into()));
        }
        if !COOLDOWN_MINUTES.contains(&self.cooldown_minutes) {
            return Err(Invalid("the time between notifications is outside 5 to 1440 min".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alert {
    Low,
    Critical,
}

/// Each kind of alert has its own cooldown, so a recent "low" never delays "critical".
#[derive(Default)]
pub struct BatteryAlerts {
    last_low: Option<Instant>,
    last_critical: Option<Instant>,
}

impl BatteryAlerts {
    /// The notification to show for this reading, if any.
    pub fn check(&mut self, reading: &Reading, settings: &AlertSettings) -> Option<Alert> {
        if !settings.enabled || reading.charge != Charge::Discharging || reading.percent > settings.low_percent {
            return None;
        }
        let cooldown = Duration::from_secs(60 * u64::from(settings.cooldown_minutes));
        let due = |last: Option<Instant>| last.is_none_or(|at| reading.taken.duration_since(at) >= cooldown);
        if reading.percent <= settings.critical_percent {
            if !due(self.last_critical) {
                return None;
            }
            self.last_critical = Some(reading.taken);
            // Readings are rough. If the next one is a little higher, "low" adds nothing.
            self.last_low = Some(reading.taken);
            Some(Alert::Critical)
        } else {
            if !due(self.last_low) {
                return None;
            }
            self.last_low = Some(reading.taken);
            Some(Alert::Low)
        }
    }
}
