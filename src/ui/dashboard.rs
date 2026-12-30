//! The state of the mouse at a glance.

use super::{
    Tab,
    widgets::{ACCENT, BAD, GOOD, card, note},
};
use crate::app::Core;
use eframe::egui::{Color32, ProgressBar, RichText, Ui};
use glorious_control::{device::detection::Link, features::battery::Charge};

/// Keeps the cards of a row at the same height.
const CARD_HEIGHT: f32 = 66.0;

/// Returns the tab the user wants to go to.
pub fn show(ui: &mut Ui, core: &Core) -> Option<Tab> {
    let mut go_to = None;
    ui.columns(2, |columns| {
        connection(&mut columns[0], core);
        battery(&mut columns[1], core);
        let applied = &core.settings.applied;
        let dpi = applied.dpi.map(|dpi| dpi.to_string());
        if last_applied(&mut columns[0], "DPI", dpi, "Edit DPI") {
            go_to = Some(Tab::Dpi);
        }
        let rate = applied.polling_hz.map(|hz| format!("{hz} Hz"));
        if last_applied(&mut columns[1], "Polling rate", rate, "Edit performance") {
            go_to = Some(Tab::Performance);
        }
    });
    card(ui, "About these values", |ui| {
        note(
            ui,
            "The mouse only reports its battery and firmware. DPI and polling rate are the ones last applied from \
             here, and they stop being right if you change them with the mouse's own buttons or another program.",
        );
        if let Some(profile) = &core.settings.applied.profile {
            note(ui, &format!("Last profile applied: {profile}"));
        }
    });
    go_to
}

fn connection(ui: &mut Ui, core: &Core) {
    card(ui, "Connection", |ui| {
        ui.set_min_height(CARD_HEIGHT);
        let (text, color) = match core.device.link {
            None => ("Not connected", BAD),
            Some(_) if core.device.asleep => ("Asleep or off", ACCENT),
            Some(_) => ("Connected", GOOD),
        };
        big(ui, text, color);
        match (core.device.link, core.device.firmware) {
            (None, _) => ui.weak("Plug in the receiver or the cable."),
            (Some(Link::Wired), Some(version)) => ui.weak(format!("USB cable, mouse firmware {version}")),
            (Some(Link::Wireless), Some(version)) => ui.weak(format!("2.4 GHz, receiver firmware {version}")),
            (Some(link), None) => ui.weak(link.label()),
        };
    });
}

fn battery(ui: &mut Ui, core: &Core) {
    card(ui, "Battery", |ui| {
        ui.set_min_height(CARD_HEIGHT);
        let Some(reading) = core.device.battery else {
            big(ui, "Unknown", ui.visuals().weak_text_color());
            ui.weak(core.device.problem.as_deref().unwrap_or("There is no reading yet."));
            return;
        };
        let color = match reading.charge {
            Charge::Discharging if reading.percent <= core.settings.battery_alerts.low_percent => BAD,
            Charge::Discharging => ACCENT,
            Charge::Charging | Charge::Full => GOOD,
        };
        ui.horizontal(|ui| {
            big(ui, &format!("{} %", reading.percent), color);
            ui.add(ProgressBar::new(f32::from(reading.percent) / 100.0).fill(color).desired_height(14.0));
        });
        ui.horizontal(|ui| {
            let age = reading.taken.elapsed().as_secs() / 60;
            let when = if age == 0 { "just now".to_owned() } else { format!("{age} min ago") };
            ui.weak(format!("{}, read {when}", reading.charge.label()));
            if ui.small_button("Read again").clicked() {
                core.check_battery();
            }
        });
    });
}

fn last_applied(ui: &mut Ui, title: &str, value: Option<String>, edit: &str) -> bool {
    card(ui, title, |ui| {
        ui.set_min_height(CARD_HEIGHT);
        match &value {
            Some(value) => big(ui, value, ui.visuals().strong_text_color()),
            None => big(ui, "Unknown", ui.visuals().weak_text_color()),
        }
        ui.horizontal(|ui| {
            ui.weak(if value.is_some() { "Last applied" } else { "Nothing applied from here yet" });
            ui.small_button(edit).clicked()
        })
        .inner
    })
}

fn big(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(26.0).strong().color(color));
}
