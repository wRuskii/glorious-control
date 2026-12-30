//! Preferences of the application.

use super::widgets::{card, choose, note, row};
use crate::app::Core;
use eframe::egui::{DragValue, Ui};
use glorious_control::{
    config::settings::{CHECK_MINUTES, LogLevel},
    notifications::battery_alerts::{COOLDOWN_MINUTES, THRESHOLD},
};

pub fn show(ui: &mut Ui, core: &mut Core) {
    let before = (core.settings.battery_check_minutes, core.settings.log_level, core.settings.battery_alerts);
    let settings = &mut core.settings;

    card(ui, "Battery notifications", |ui| {
        let alerts = &mut settings.battery_alerts;
        ui.checkbox(&mut alerts.enabled, "Notify when the battery is low");
        ui.add_enabled_ui(alerts.enabled, |ui| {
            // The critical threshold always stays below the low one.
            let (least, most) = (*THRESHOLD.start(), *THRESHOLD.end());
            row(ui, "Low", |ui| ui.add(DragValue::new(&mut alerts.low_percent).range(least + 1..=most).suffix(" %")));
            alerts.critical_percent = alerts.critical_percent.min(alerts.low_percent - 1);
            row(ui, "Critical", |ui| {
                ui.add(DragValue::new(&mut alerts.critical_percent).range(least..=alerts.low_percent - 1).suffix(" %"))
            });
            row(ui, "Repeat after", |ui| {
                ui.add(DragValue::new(&mut alerts.cooldown_minutes).range(COOLDOWN_MINUTES).suffix(" min"))
            });
        });
        row(ui, "Read the battery every", |ui| {
            ui.add(DragValue::new(&mut settings.battery_check_minutes).range(CHECK_MINUTES).suffix(" min"))
        });
        note(ui, "The mouse does not announce its battery level, so it has to be asked from time to time.");
    });
    card(ui, "Startup and background", |ui| {
        ui.checkbox(&mut settings.keep_running, "Keep running in the notification area when the window is closed");
        ui.checkbox(&mut settings.start_hidden, "Start without opening the window");
        note(
            ui,
            "Battery notifications need the program running. To start it with Windows, press Win + R, open \
             shell:startup and leave a shortcut to this program there.",
        );
    });
    card(ui, "Log and files", |ui| {
        row(ui, "Log", |ui| choose(ui, "log", &mut settings.log_level, &LogLevel::ALL, LogLevel::label));
        row(ui, "Folder", |ui| ui.weak(core.data_dir.display().to_string()));
        row(ui, "Version", |ui| ui.weak(env!("CARGO_PKG_VERSION")));
    });

    if before != (core.settings.battery_check_minutes, core.settings.log_level, core.settings.battery_alerts) {
        core.settings_changed();
    }
}
