//! Lighting.

use crate::{
    device::{
        capabilities::{EFFECT_COLORS, EFFECT_SPEED},
        protocol::Command,
    },
    features::{Invalid, Slot},
};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// Written as `#RRGGBB` in files.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const WHITE: Self = Self([255; 3]);
}

impl TryFrom<String> for Rgb {
    type Error = Invalid;

    fn try_from(text: String) -> Result<Self, Invalid> {
        text.strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map(|value| {
                let [_, r, g, b] = value.to_be_bytes();
                Self([r, g, b])
            })
            .ok_or_else(|| Invalid("a color is not written as #RRGGBB".into()))
    }
}

impl From<Rgb> for String {
    fn from(Rgb([r, g, b]): Rgb) -> Self {
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Off,
    #[default]
    Glorious,
    SeamlessBreathing,
    Breathing,
    SingleColor,
    BreathingSingleColor,
    Tail,
    Rave,
    Wave,
}

impl Effect {
    pub const ALL: [Self; 9] = [
        Self::Glorious,
        Self::SeamlessBreathing,
        Self::Breathing,
        Self::SingleColor,
        Self::BreathingSingleColor,
        Self::Tail,
        Self::Rave,
        Self::Wave,
        Self::Off,
    ];

    /// The manufacturer's names.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Glorious => "Glorious mode",
            Self::SeamlessBreathing => "Seamless breathing",
            Self::Breathing => "Breathing",
            Self::SingleColor => "Single color",
            Self::BreathingSingleColor => "Breathing (single color)",
            Self::Tail => "Tail",
            Self::Rave => "Rave",
            Self::Wave => "Wave",
        }
    }

    const fn id(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Glorious => 1,
            Self::SeamlessBreathing => 2,
            Self::Breathing => 3,
            Self::SingleColor => 4,
            Self::BreathingSingleColor => 5,
            Self::Tail => 6,
            Self::Rave => 7,
            Self::Wave => 8,
        }
    }

    /// How many colors the effect takes. `None` if they cannot be chosen.
    pub const fn colors(self) -> Option<RangeInclusive<usize>> {
        match self {
            Self::Breathing => Some(2..=EFFECT_COLORS),
            Self::SingleColor | Self::BreathingSingleColor => Some(1..=1),
            Self::Rave => Some(1..=2),
            _ => None,
        }
    }

    pub const fn has_speed(self) -> bool {
        !matches!(self, Self::Off | Self::SingleColor)
    }

    /// Time per step, in the unit each effect uses. Lower is faster.
    const fn delay(self, speed: u8) -> u8 {
        let delay = 105 - speed;
        match self {
            Self::Off | Self::SingleColor => 0,
            Self::Rave | Self::Wave => delay * 2,
            _ => delay / 5,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lighting {
    pub effect: Effect,
    /// 0 to 100.
    pub speed: u8,
    /// Kept when the effect changes. Each effect uses as many as it can.
    pub colors: Vec<Rgb>,
    /// 0 to 255.
    pub brightness_wired: u8,
    pub brightness_wireless: u8,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            effect: Effect::default(),
            speed: 40,
            colors: vec![Rgb([255, 0, 0]), Rgb([0, 0, 255])],
            brightness_wired: 255,
            brightness_wireless: 128,
        }
    }
}

impl Lighting {
    /// The colors the current effect uses.
    pub fn used_colors(&self) -> &[Rgb] {
        let most = self.effect.colors().map_or(0, |range| *range.end());
        &self.colors[..self.colors.len().min(most)]
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        if !EFFECT_SPEED.contains(&self.speed) {
            return Err(Invalid(format!("an effect speed of {} is outside 0 to 100", self.speed)));
        }
        if self.colors.len() > EFFECT_COLORS {
            return Err(Invalid(format!("there are {} effect colors, more than {EFFECT_COLORS}", self.colors.len())));
        }
        match self.effect.colors() {
            Some(range) if self.colors.len() < *range.start() => {
                Err(Invalid(format!("the {} effect needs {} colors", self.effect.label(), range.start())))
            }
            _ => Ok(()),
        }
    }

    pub fn commands(&self, slot: Slot) -> Result<Vec<Command>, Invalid> {
        self.validate()?;
        const FIXED: usize = 5;
        let colors = self.used_colors();
        let mut payload = [0; FIXED + 3 * EFFECT_COLORS];
        payload[..FIXED].copy_from_slice(&[slot.number(), 0xFF, self.effect.id(), 0, self.effect.delay(self.speed)]);
        for (i, color) in colors.iter().enumerate() {
            payload[FIXED + 3 * i..][..3].copy_from_slice(&color.0);
        }
        if self.effect == Effect::SeamlessBreathing {
            payload[FIXED] = 0xFF; // sent by the official software, past the declared length
        }
        let effect = Command::new(2, 0x00, payload).declaring((FIXED + 3 * colors.len()) as u8);
        let brightness = |wired: bool, value| Command::new(2, 0x02, [u8::from(wired), value]);
        Ok(vec![effect, brightness(true, self.brightness_wired), brightness(false, self.brightness_wireless)])
    }
}
