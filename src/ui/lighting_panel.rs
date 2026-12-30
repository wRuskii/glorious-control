//! Lighting effects.

use super::widgets::{card, edit_color, note, row};
use eframe::egui::{Button, Slider, Ui};
use glorious_control::{
    device::capabilities::EFFECT_SPEED,
    features::rgb::{Effect, Lighting, Rgb},
};
use std::ops::RangeInclusive;

pub fn show(ui: &mut Ui, lighting: &mut Lighting) {
    card(ui, "Effect", |ui| {
        ui.horizontal_wrapped(|ui| {
            for effect in Effect::ALL {
                ui.selectable_value(&mut lighting.effect, effect, effect.label());
            }
        });
        if lighting.effect.has_speed() {
            row(ui, "Speed", |ui| ui.add(Slider::new(&mut lighting.speed, EFFECT_SPEED).suffix(" %")));
        }
        if let Some(range) = lighting.effect.colors() {
            row(ui, "Colors", |ui| colors(ui, &mut lighting.colors, range));
        }
    });
    card(ui, "Brightness", |ui| {
        row(ui, "Over the air", |ui| brightness(ui, &mut lighting.brightness_wireless));
        row(ui, "With the cable", |ui| brightness(ui, &mut lighting.brightness_wired));
        note(ui, "Lights use a good part of the battery. Lower the first one to make it last longer.");
    });
}

fn colors(ui: &mut Ui, colors: &mut Vec<Rgb>, range: RangeInclusive<usize>) {
    let (least, most) = (*range.start(), *range.end());
    if colors.len() < least {
        colors.resize(least, Rgb::WHITE);
    }
    let used = colors.len().min(most);
    for color in &mut colors[..used] {
        edit_color(ui, color);
    }
    if least == most {
        return;
    }
    if ui.add_enabled(used < most, Button::new("Add")).clicked() {
        colors.truncate(used);
        colors.push(Rgb::WHITE);
    }
    if ui.add_enabled(used > least, Button::new("Remove")).clicked() {
        colors.truncate(used - 1);
    }
}

fn brightness(ui: &mut Ui, value: &mut u8) {
    let percent = |value: f64| format!("{:.0} %", value / 2.55);
    ui.add(Slider::new(value, 0..=255).custom_formatter(move |value, _| percent(value)).custom_parser(|text| {
        let percent: f64 = text.trim().trim_end_matches('%').trim().parse().ok()?;
        Some((percent * 2.55).round())
    }));
}
