//! What the Model D Wireless is known to accept. Sources are in `docs/HARDWARE.md`.
//!
//! Values outside these limits are never sent, even if a configuration file asks for them.

use std::ops::RangeInclusive;

/// On-board profile slots.
pub const SLOTS: RangeInclusive<u8> = 1..=3;

/// The stage packet has a count field, but only four stages have ever been seen in use,
/// so switching single stages off is not offered.
pub const DPI_STAGES: usize = 4;
pub const DPI: RangeInclusive<u16> = 200..=19_000;
pub const DPI_STEP: u16 = 50;

/// Limits given by the manufacturer. The firmware takes lower values, but users report
/// double clicks with them (mxw issue #3).
pub const DEBOUNCE_MS: RangeInclusive<u8> = 4..=16;

pub const SLEEP_MINUTES: RangeInclusive<u8> = 1..=60;

pub const EFFECT_SPEED: RangeInclusive<u8> = 0..=100;
pub const EFFECT_COLORS: usize = 6;

/// Highest usage in the mouse's own keyboard report descriptor. F13-F24 are above it.
pub const KEY_USAGE_MAX: u8 = 0x65;
