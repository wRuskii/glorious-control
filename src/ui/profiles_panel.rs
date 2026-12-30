//! Creates, renames, deletes, imports and exports profiles.

use super::widgets::{BAD, card, note, row};
use crate::{app::Core, platform};
use eframe::egui::{Button, Context, RichText, TextEdit, Ui};
use glorious_control::{
    features::Slot,
    profiles::{NAME_MAX, Profile, storage},
};
use std::{path::PathBuf, sync::mpsc, thread};

enum Dialog {
    Import(PathBuf),
    Export(PathBuf, Box<Profile>),
    Cancelled,
}

#[derive(Default)]
pub struct State {
    /// The name being edited, and the profile it belongs to.
    name: Option<(usize, String)>,
    /// The profile whose deletion is waiting to be confirmed.
    deleting: Option<usize>,
    /// Set while a file dialog is open.
    dialog: Option<mpsc::Receiver<Dialog>>,
}

impl State {
    pub fn show(&mut self, ui: &mut Ui, core: &mut Core) {
        card(ui, "Profiles on this computer", |ui| {
            let mut chosen = core.profiles.selected_index();
            ui.horizontal_wrapped(|ui| {
                for (i, profile) in core.profiles.all().iter().enumerate() {
                    ui.selectable_value(&mut chosen, i, &profile.name);
                }
            });
            if chosen != core.profiles.selected_index() {
                core.profiles.select(chosen);
            }
            ui.separator();
            ui.horizontal(|ui| {
                let room = !core.profiles.is_full();
                if ui.add_enabled(room, Button::new("New")).clicked() {
                    add(core, Profile::new("New profile"));
                }
                if ui.add_enabled(room, Button::new("Duplicate")).clicked() {
                    add(core, core.profiles.selected().clone());
                }
                let idle = self.dialog.is_none();
                if ui.add_enabled(room && idle, Button::new("Import...")).clicked() {
                    self.open_dialog(ui.ctx(), || match platform::ask_file_to_open() {
                        Some(path) => Dialog::Import(path),
                        None => Dialog::Cancelled,
                    });
                }
                if ui.add_enabled(idle, Button::new("Export...")).clicked() {
                    let profile = Box::new(core.profiles.selected().clone());
                    self.open_dialog(ui.ctx(), move || match platform::ask_file_to_save(&file_name(&profile.name)) {
                        Some(path) => Dialog::Export(path, profile),
                        None => Dialog::Cancelled,
                    });
                }
            });
        });
        card(ui, "Selected profile", |ui| {
            row(ui, "Name", |ui| self.edit_name(ui, core));
            row(ui, "On-board slot", |ui| {
                let slot = &mut core.profiles.selected_mut().slot;
                for option in Slot::all() {
                    ui.selectable_value(slot, option, option.number().to_string());
                }
            });
            note(
                ui,
                "The mouse remembers three profiles. Applying this one replaces the one in its slot. To switch \
                 between slots without this program, give a button the function \"Next on-board slot\".",
            );
            self.delete(ui, core);
        });
    }

    /// Renames while typing, so that leaving the panel halfway loses nothing.
    fn edit_name(&mut self, ui: &mut Ui, core: &mut Core) {
        let selected = core.profiles.selected_index();
        if self.name.as_ref().is_none_or(|(profile, _)| *profile != selected) {
            self.name = Some((selected, core.profiles.selected().name.clone()));
        }
        let Some((_, name)) = &mut self.name else { return };
        let response = ui.add(TextEdit::singleline(name).char_limit(NAME_MAX).desired_width(260.0));
        if let Err(why) = core.profiles.rename_selected(name) {
            ui.colored_label(BAD, format!("Not changed: {why}."));
        }
        if response.lost_focus() {
            self.name = None;
        }
    }

    fn delete(&mut self, ui: &mut Ui, core: &mut Core) {
        let selected = core.profiles.selected_index();
        ui.horizontal(|ui| {
            if self.deleting == Some(selected) {
                if ui.button(RichText::new("Yes, delete it").color(BAD)).clicked() {
                    core.profiles.delete_selected();
                    core.save();
                    (self.deleting, self.name) = (None, None);
                }
                if ui.button("Keep it").clicked() {
                    self.deleting = None;
                }
            } else {
                let button = ui.add_enabled(core.profiles.all().len() > 1, Button::new("Delete"));
                if button.on_disabled_hover_text("There has to be at least one profile").clicked() {
                    self.deleting = Some(selected);
                }
            }
        });
    }

    /// File dialogs block, so each one gets a thread of its own until it is answered.
    fn open_dialog(&mut self, context: &Context, ask: impl FnOnce() -> Dialog + Send + 'static) {
        let (answer, dialog) = mpsc::channel();
        let context = context.clone();
        let started = thread::Builder::new().name("file-dialog".into()).spawn(move || {
            // Fails if the window was closed first, and then the answer no longer matters.
            let _ = answer.send(ask());
            context.request_repaint();
        });
        match started {
            Ok(_) => self.dialog = Some(dialog),
            Err(error) => log::error!("event=dialog_failed error={error:?}"),
        }
    }

    /// Does what the user chose in the file dialog, once it is closed.
    pub fn finish_dialog(&mut self, core: &mut Core) {
        let answer = match self.dialog.as_ref().map(mpsc::Receiver::try_recv) {
            None | Some(Err(mpsc::TryRecvError::Empty)) => return,
            Some(Err(mpsc::TryRecvError::Disconnected)) => Dialog::Cancelled,
            Some(Ok(answer)) => answer,
        };
        self.dialog = None;
        match answer {
            Dialog::Cancelled => {}
            Dialog::Import(path) => match storage::import(&path) {
                Ok(profile) => {
                    add(core, profile);
                    core.info("Profile imported.");
                }
                Err(why) => core.error(format!("The profile was not imported: {why}")),
            },
            Dialog::Export(path, profile) => match storage::export(&profile, &path) {
                Ok(()) => core.info("Profile exported."),
                Err(why) => core.error(format!("The profile was not exported: {why}")),
            },
        }
    }
}

fn add(core: &mut Core, profile: Profile) {
    match core.profiles.add(profile) {
        Ok(()) => core.save(),
        Err(why) => core.error(why.to_string()),
    }
}

/// The profile's name without the characters Windows does not allow in file names.
fn file_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    format!("{}.toml", safe.trim_matches([' ', '.']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names() {
        assert_eq!(file_name("CS: 2/ñ?"), "CS_ 2_ñ_.toml");
        assert_eq!(file_name(r"..\..\x"), r"_.._x.toml");
    }
}
