//! Lift-off distance and sleep delay.

use crate::{
    device::{capabilities::SLEEP_MINUTES, protocol::Command},
    features::Invalid,
};
use serde::{Deserialize, Serialize};

/// Height at which the sensor stops tracking.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum LiftOff {
    #[default]
    #[serde(rename = "1mm")]
    OneMm,
    #[serde(rename = "2mm")]
    TwoMm,
}

impl LiftOff {
    pub const ALL: [Self; 2] = [Self::OneMm, Self::TwoMm];

    pub const fn label(self) -> &'static str {
        match self {
            Self::OneMm => "1 mm",
            Self::TwoMm => "2 mm",
        }
    }

    pub fn command(self) -> Command {
        Command::new(1, 0x07, [self as u8])
    }
}

/// When the mouse goes to sleep over the air. The factory value is not documented and cannot
/// be read, so by default it is left alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepDelay {
    #[default]
    Unchanged,
    Never,
    Minutes(u8),
}

impl SleepDelay {
    pub fn validate(self) -> Result<(), Invalid> {
        match self {
            Self::Minutes(minutes) if !SLEEP_MINUTES.contains(&minutes) => Err(Invalid(format!(
                "a sleep delay of {minutes} min is outside {} to {}",
                SLEEP_MINUTES.start(),
                SLEEP_MINUTES.end()
            ))),
            _ => Ok(()),
        }
    }

    pub fn command(self) -> Result<Option<Command>, Invalid> {
        self.validate()?;
        let seconds = match self {
            Self::Unchanged => return Ok(None),
            Self::Never => u16::MAX,
            Self::Minutes(minutes) => u16::from(minutes) * 60,
        };
        Ok(Some(Command::new(0, 0x07, seconds.to_be_bytes())))
    }
}
