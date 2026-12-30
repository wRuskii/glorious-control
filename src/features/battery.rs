//! Battery readings.
//!
//! The mouse gives a percentage when asked, and nothing else: it does not announce changes
//! and has no charging flag. Charging is inferred from the cable being connected.

use crate::device::detection::Link;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Charge {
    Discharging,
    Charging,
    Full,
}

impl Charge {
    pub fn infer(link: Link, percent: u8) -> Self {
        match link {
            Link::Wireless => Self::Discharging,
            Link::Wired if percent >= 100 => Self::Full,
            Link::Wired => Self::Charging,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Discharging => "On battery",
            Self::Charging => "Charging",
            Self::Full => "Fully charged",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reading {
    pub percent: u8,
    pub charge: Charge,
    pub taken: Instant,
}
