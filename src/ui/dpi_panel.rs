//! Sensitivity stages.

use super::widgets::{card, edit_color, note};
use eframe::egui::{Slider, Ui};
use glorious_control::{
    device::capabilities::{DPI, DPI_STEP},
    features::dpi::DpiSettings,
};

pub fn show(ui: &mut Ui, settings: &mut DpiSettings) {
    card(ui, "Sensitivity stages", |ui| {
        for (number, stage) in (1..).zip(&mut settings.stages) {
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.default_stage, number, format!("Stage {number}"));
                edit_color(ui, &mut stage.color);
                ui.spacing_mut().slider_width = 380.0;
                ui.add(Slider::new(&mut stage.dpi, DPI).step_by(f64::from(DPI_STEP)).logarithmic(true));
            });
        }
        ui.add_space(4.0);
        note(
            ui,
            "The marked stage is the one in use after applying. The color is what the mouse shows when it switches \
             to that stage. The DPI button goes from one to the next.",
        );
        note(ui, "The mouse always has four stages. For fewer, give the same DPI to two of them.");
        if ui.button("Factory stages").clicked() {
            *settings = DpiSettings::default();
        }
    });
}
