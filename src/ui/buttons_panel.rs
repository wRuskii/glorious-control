//! What each button does.

use super::widgets::{card, choose, note};
use eframe::egui::{ComboBox, Grid, Ui};
use glorious_control::features::buttons::{
    Action, Button, ButtonMap, DpiFunction, KEYS, KeyStroke, MODIFIERS, MediaFunction, MouseFunction, key_name,
};

pub fn show(ui: &mut Ui, map: &mut ButtonMap) {
    card(ui, "Buttons", |ui| {
        Grid::new("buttons").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
            for button in Button::ALL {
                ui.label(button.label());
                ui.push_id(button.label(), |ui| ui.horizontal(|ui| action_editor(ui, map.get_mut(button))));
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        note(ui, "The mouse does all of this by itself, even on another computer. Key names follow the US layout.");
        if ui.button("Factory buttons").clicked() {
            *map = ButtonMap::default();
        }
    });
}

fn action_editor(ui: &mut Ui, action: &mut Action) {
    /// Each kind with the action it starts from.
    const KINDS: [(&str, Action); 5] = [
        ("Mouse", Action::Mouse(MouseFunction::Left)),
        ("Key", Action::Key(KeyStroke { usage: 0x04, modifiers: 0 })),
        ("Media", Action::Media(MediaFunction::PlayPause)),
        ("DPI", Action::Dpi(DpiFunction::CycleUp)),
        ("Disabled", Action::Disabled),
    ];
    let current = KINDS.iter().position(|(_, kind)| std::mem::discriminant(kind) == std::mem::discriminant(action));
    let label = current.map_or("", |i| KINDS[i].0);
    ComboBox::from_id_salt("kind").width(110.0).selected_text(label).show_ui(ui, |ui| {
        for (i, (label, first)) in KINDS.into_iter().enumerate() {
            if ui.selectable_label(current == Some(i), label).clicked() && current != Some(i) {
                *action = first;
            }
        }
    });
    match action {
        Action::Mouse(function) => choose(ui, "mouse", function, MouseFunction::ALL, MouseFunction::label),
        Action::Media(function) => choose(ui, "media", function, MediaFunction::ALL, MediaFunction::label),
        Action::Dpi(function) => choose(ui, "dpi", function, DpiFunction::ALL, DpiFunction::label),
        Action::Key(key) => key_editor(ui, key),
        Action::Disabled => {}
    }
}

fn key_editor(ui: &mut Ui, key: &mut KeyStroke) {
    const NO_KEY: &str = "(none)";
    ComboBox::from_id_salt("key").width(130.0).selected_text(key_name(key.usage).unwrap_or(NO_KEY)).show_ui(ui, |ui| {
        for &(usage, name) in [(0, NO_KEY)].iter().chain(KEYS) {
            ui.selectable_value(&mut key.usage, usage, name);
        }
    });
    for (bit, name) in MODIFIERS {
        let mut held = key.modifiers & bit != 0;
        if ui.checkbox(&mut held, name).changed() {
            key.modifiers ^= bit;
        }
    }
}
