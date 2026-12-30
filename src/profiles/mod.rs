//! Mouse profiles kept on this computer.

pub mod manager;
pub mod storage;

use crate::{
    device::protocol::Command,
    features::{
        Invalid, Slot,
        buttons::ButtonMap,
        debounce::Debounce,
        dpi::DpiSettings,
        polling_rate::PollingRate,
        rgb::Lighting,
        sensor::{LiftOff, SleepDelay},
    },
};
use serde::{Deserialize, Serialize};

pub const NAME_MAX: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Dpi,
    Performance,
    Buttons,
    Lighting,
}

impl Section {
    pub const ALL: [Self; 4] = [Self::Dpi, Self::Performance, Self::Buttons, Self::Lighting];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dpi => "DPI",
            Self::Performance => "performance",
            Self::Buttons => "buttons",
            Self::Lighting => "lighting",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Performance {
    pub polling_rate: PollingRate,
    pub debounce_ms: Debounce,
    pub lift_off: LiftOff,
    pub sleep: SleepDelay,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    /// Where the mouse stores it.
    #[serde(default)]
    pub slot: Slot,
    #[serde(default)]
    pub performance: Performance,
    #[serde(default)]
    pub dpi: DpiSettings,
    #[serde(default)]
    pub lighting: Lighting,
    #[serde(default)]
    pub buttons: ButtonMap,
}

impl Profile {
    /// Factory settings, as far as they are documented.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            slot: Slot::default(),
            performance: Performance::default(),
            dpi: DpiSettings::default(),
            lighting: Lighting::default(),
            buttons: ButtonMap::default(),
        }
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        self.performance.sleep.validate()?;
        self.dpi.validate()?;
        self.lighting.validate()?;
        self.buttons.validate()
    }

    /// The packets that write `sections` to the mouse. The slot is activated first, because
    /// polling rate, lift-off and brightness go to whichever slot is active.
    pub fn commands(&self, sections: &[Section]) -> Result<Vec<Command>, Invalid> {
        let mut commands = vec![self.slot.activate()];
        for section in sections {
            match section {
                Section::Dpi => commands.extend(self.dpi.commands(self.slot)?),
                Section::Performance => {
                    let Performance { polling_rate, debounce_ms, lift_off, sleep } = self.performance;
                    commands.extend([polling_rate.command(), lift_off.command(), debounce_ms.command(self.slot)]);
                    commands.extend(sleep.command()?);
                }
                Section::Buttons => commands.extend(self.buttons.commands(self.slot)?),
                Section::Lighting => commands.extend(self.lighting.commands(self.slot)?),
            }
        }
        Ok(commands)
    }
}

pub fn validate_name(name: &str) -> Result<(), Invalid> {
    if name.trim().is_empty() {
        Err(Invalid("a profile needs a name".into()))
    } else if name.chars().count() > NAME_MAX {
        Err(Invalid(format!("a profile name is longer than {NAME_MAX} characters")))
    } else if name.chars().any(char::is_control) {
        Err(Invalid("a profile name has control characters".into()))
    } else {
        Ok(())
    }
}
