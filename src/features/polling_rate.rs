//! How often the mouse reports its position.

use crate::{device::protocol::Command, features::Invalid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub enum PollingRate {
    Hz125,
    Hz250,
    Hz500,
    #[default]
    Hz1000,
}

impl PollingRate {
    pub const ALL: [Self; 4] = [Self::Hz125, Self::Hz250, Self::Hz500, Self::Hz1000];

    pub const fn hz(self) -> u16 {
        1000 / self.interval_ms() as u16
    }

    pub const fn interval_ms(self) -> u8 {
        match self {
            Self::Hz125 => 8,
            Self::Hz250 => 4,
            Self::Hz500 => 2,
            Self::Hz1000 => 1,
        }
    }

    pub fn command(self) -> Command {
        Command::new(1, 0x00, [self.interval_ms()])
    }
}

impl TryFrom<u16> for PollingRate {
    type Error = Invalid;

    fn try_from(hz: u16) -> Result<Self, Invalid> {
        Self::ALL
            .into_iter()
            .find(|rate| rate.hz() == hz)
            .ok_or_else(|| Invalid(format!("{hz} Hz is not supported (125, 250, 500 or 1000)")))
    }
}

impl From<PollingRate> for u16 {
    fn from(rate: PollingRate) -> Self {
        rate.hz()
    }
}
