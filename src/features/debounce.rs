//! How long a button is ignored after it changes.
//!
//! The contacts of a switch bounce when they close. If the mouse listens again too soon it
//! reads the bounce as a second click, and if it waits too long, quick clicks come late.

use crate::{
    device::{capabilities::DEBOUNCE_MS, protocol::Command},
    features::{Invalid, Slot},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Debounce(u8);

impl Debounce {
    pub const fn ms(self) -> u8 {
        self.0
    }

    pub fn command(self, slot: Slot) -> Command {
        // The official software declares one byte here, although it sends two.
        Command::new(0, 0x08, [slot.number(), self.0]).declaring(1)
    }
}

/// The factory value.
impl Default for Debounce {
    fn default() -> Self {
        Self(10)
    }
}

impl TryFrom<u8> for Debounce {
    type Error = Invalid;

    fn try_from(ms: u8) -> Result<Self, Invalid> {
        if DEBOUNCE_MS.contains(&ms) {
            Ok(Self(ms))
        } else {
            Err(Invalid(format!("a debounce of {ms} ms is outside {} to {}", DEBOUNCE_MS.start(), DEBOUNCE_MS.end())))
        }
    }
}

impl From<Debounce> for u8 {
    fn from(debounce: Debounce) -> Self {
        debounce.0
    }
}
