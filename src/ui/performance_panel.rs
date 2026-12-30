//! Polling rate, debounce, lift-off and sleep.

use super::widgets::{ACCENT, card, note, row};
use eframe::egui::{ComboBox, Slider, Ui};
use glorious_control::{
    device::capabilities::{DEBOUNCE_MS, SLEEP_MINUTES},
    features::{
        debounce::Debounce,
        polling_rate::PollingRate,
        sensor::{LiftOff, SleepDelay},
    },
    profiles::Performance,
};

pub fn show(ui: &mut Ui, settings: &mut Performance) {
    card(ui, "Polling rate", |ui| {
        ui.horizontal(|ui| {
            for rate in PollingRate::ALL {
                ui.selectable_value(&mut settings.polling_rate, rate, format!("{} Hz", rate.hz()));
            }
        });
        note(ui, "How often the mouse reports its position. Higher is smoother and uses more battery.");
    });
    card(ui, "Debounce", |ui| {
        let mut ms = settings.debounce_ms.ms();
        ui.add(Slider::new(&mut ms, DEBOUNCE_MS).suffix(" ms"));
        if let Ok(debounce) = Debounce::try_from(ms) {
            settings.debounce_ms = debounce;
        }
        note(
            ui,
            "A switch bounces for a moment when pressed. During this time the mouse ignores it, so that one press is \
             not read as two. Lower lets you click faster. Higher stops a worn switch from double-clicking.",
        );
        if ms < Debounce::default().ms() {
            ui.colored_label(ACCENT, "Below the factory 10 ms. If you get double clicks, raise it.");
        }
    });
    card(ui, "Sensor and power", |ui| {
        row(ui, "Lift-off distance", |ui| {
            for distance in LiftOff::ALL {
                ui.selectable_value(&mut settings.lift_off, distance, distance.label());
            }
        });
        row(ui, "Sleep after", |ui| {
            ComboBox::from_id_salt("sleep").width(160.0).selected_text(sleep_label(settings.sleep)).show_ui(ui, |ui| {
                let minutes = [1, 5, 10, 15, 30, 60].into_iter().filter(|minutes| SLEEP_MINUTES.contains(minutes));
                let fixed = [SleepDelay::Unchanged, SleepDelay::Never];
                for delay in fixed.into_iter().chain(minutes.map(SleepDelay::Minutes)) {
                    ui.selectable_value(&mut settings.sleep, delay, sleep_label(delay));
                }
            });
        });
    });
}

fn sleep_label(delay: SleepDelay) -> String {
    match delay {
        SleepDelay::Unchanged => "Leave as it is".into(),
        SleepDelay::Never => "Never".into(),
        SleepDelay::Minutes(minutes) => format!("{minutes} min"),
    }
}
