//! Sensitivity stages.

use crate::{
    device::{
        capabilities::{DPI, DPI_STAGES},
        protocol::Command,
    },
    features::{Invalid, Slot, rgb::Rgb},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DpiStage {
    pub dpi: u16,
    /// Shown by the mouse when it switches to this stage.
    pub color: Rgb,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DpiSettings {
    /// Counted from 1.
    pub default_stage: u8,
    pub stages: [DpiStage; DPI_STAGES],
}

/// The factory stages.
impl Default for DpiSettings {
    fn default() -> Self {
        let stage = |dpi, r, g, b| DpiStage { dpi, color: Rgb([r, g, b]) };
        Self {
            default_stage: 3,
            stages: [stage(400, 255, 255, 0), stage(800, 0, 0, 255), stage(1600, 255, 0, 0), stage(3200, 0, 255, 0)],
        }
    }
}

impl DpiSettings {
    pub fn default_dpi(&self) -> Option<u16> {
        let index = usize::from(self.default_stage).checked_sub(1)?;
        self.stages.get(index).map(|stage| stage.dpi)
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        if self.default_dpi().is_none() {
            return Err(Invalid(format!("DPI stage {} does not exist (1 to {DPI_STAGES})", self.default_stage)));
        }
        match self.stages.iter().find(|stage| !DPI.contains(&stage.dpi)) {
            Some(stage) => Err(Invalid(format!("{} DPI is outside {} to {}", stage.dpi, DPI.start(), DPI.end()))),
            None => Ok(()),
        }
    }

    pub fn commands(&self, slot: Slot) -> Result<Vec<Command>, Invalid> {
        self.validate()?;

        let mut values = [0; 2 + 4 * DPI_STAGES];
        values[0] = slot.number();
        values[1] = DPI_STAGES as u8;
        // The packet has room for six colors, of which four are used.
        let mut colors = [0; 1 + 3 * 6];
        colors[0] = slot.number();
        for (i, stage) in self.stages.iter().enumerate() {
            let [high, low] = stage.dpi.to_be_bytes();
            // Horizontal and vertical sensitivity, always the same.
            values[2 + 4 * i..][..4].copy_from_slice(&[high, low, high, low]);
            colors[1 + 3 * i..][..3].copy_from_slice(&stage.color.0);
        }
        Ok(vec![
            Command::new(1, 0x01, values),
            Command::new(2, 0x01, colors),
            Command::new(1, 0x02, [slot.number(), self.default_stage]),
        ])
    }
}
