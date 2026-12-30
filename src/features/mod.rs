//! What can be configured. Each module owns one kind of setting: its type, its limits, and
//! the commands that send it.
//!
//! Commands can only be built from settings that pass validation, so a hand-edited or damaged
//! file never reaches the mouse.

pub mod battery;
pub mod buttons;
pub mod debounce;
pub mod dpi;
pub mod polling_rate;
pub mod rgb;
pub mod sensor;

use crate::device::{capabilities, protocol::Command};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Why a setting was rejected, in words for the user.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Invalid(pub String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One of the three profiles stored in the mouse.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Slot(u8);

impl Slot {
    pub fn all() -> impl Iterator<Item = Self> {
        capabilities::SLOTS.map(Self)
    }

    pub const fn number(self) -> u8 {
        self.0
    }

    /// Makes the mouse switch to this slot.
    pub fn activate(self) -> Command {
        Command::new(0, 0x05, [self.0])
    }
}

impl Default for Slot {
    fn default() -> Self {
        Self(*capabilities::SLOTS.start())
    }
}

impl TryFrom<u8> for Slot {
    type Error = Invalid;

    fn try_from(number: u8) -> Result<Self, Invalid> {
        if capabilities::SLOTS.contains(&number) {
            Ok(Self(number))
        } else {
            Err(Invalid(format!("on-board slot {number} does not exist (1 to 3)")))
        }
    }
}

impl From<Slot> for u8 {
    fn from(slot: Slot) -> Self {
        slot.0
    }
}
