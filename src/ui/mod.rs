//! The window. It exists only while it is open, and repaints only on input or news.

mod buttons_panel;
mod dashboard;
mod dpi_panel;
mod lighting_panel;
mod performance_panel;
mod profiles_panel;
mod settings_panel;
mod widgets;

use crate::{
    app::Core,
    platform::icon::{self, Look},
};
use eframe::egui::{self, Align, Button, CentralPanel, ComboBox, Layout, Panel, RichText, ScrollArea, Ui};
use glorious_control::profiles::Section;
use std::{cell::RefCell, rc::Rc};
use widgets::{ACCENT, BAD, GOOD};

const TITLE: &str = "Glorious Control";

/// Blocks until the window is closed.
pub fn show_window(core: &Rc<RefCell<Core>>) -> Result<(), String> {
    let icon = icon::draw(64, Look::App);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([780.0, 520.0])
            .with_icon(egui::IconData { rgba: icon.rgba, width: icon.size, height: icon.size }),
        ..Default::default()
    };
    let core = core.clone();
    eframe::run_native(TITLE, options, Box::new(|creation| Ok(Box::new(Window::new(&creation.egui_ctx, core)))))
        .map_err(|error| error.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Dpi,
    Performance,
    Buttons,
    Lighting,
    Profiles,
    Settings,
}

impl Tab {
    const ALL: [(Self, &str); 7] = [
        (Self::Dashboard, "Dashboard"),
        (Self::Dpi, "DPI"),
        (Self::Performance, "Performance"),
        (Self::Buttons, "Buttons"),
        (Self::Lighting, "Lighting"),
        (Self::Profiles, "Profiles"),
        (Self::Settings, "Settings"),
    ];

    /// The part of the profile that this tab edits.
    const fn section(self) -> Option<Section> {
        match self {
            Self::Dpi => Some(Section::Dpi),
            Self::Performance => Some(Section::Performance),
            Self::Buttons => Some(Section::Buttons),
            Self::Lighting => Some(Section::Lighting),
            Self::Dashboard | Self::Profiles | Self::Settings => None,
        }
    }
}

struct Window {
    core: Rc<RefCell<Core>>,
    tab: Tab,
    profiles: profiles_panel::State,
}

impl Window {
    fn new(context: &egui::Context, core: Rc<RefCell<Core>>) -> Self {
        widgets::set_style(context);
        core.borrow_mut().window_opened(context.clone());
        Self { core, tab: Tab::Dashboard, profiles: profiles_panel::State::default() }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let core = &mut *self.core.borrow_mut();
        self.profiles.finish_dialog(core);

        let bar = egui::Frame::side_top_panel(ui.style()).inner_margin(12);
        Panel::top("header").frame(bar).show(ui, |ui| header(ui, core));
        Panel::bottom("footer").frame(bar).show(ui, |ui| footer(ui, core, self.tab));
        Panel::left("tabs").frame(bar).resizable(false).exact_size(140.0).show(ui, |ui| {
            for (tab, label) in Tab::ALL {
                let button = Button::selectable(self.tab == tab, RichText::new(label).size(15.0));
                if ui.add_sized([ui.available_width(), 34.0], button).clicked() && self.tab != tab {
                    self.tab = tab;
                    core.save();
                }
            }
        });
        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tab {
                Tab::Dashboard => {
                    if let Some(tab) = dashboard::show(ui, core) {
                        self.tab = tab;
                    }
                }
                Tab::Dpi => dpi_panel::show(ui, &mut core.profiles.selected_mut().dpi),
                Tab::Performance => performance_panel::show(ui, &mut core.profiles.selected_mut().performance),
                Tab::Buttons => buttons_panel::show(ui, &mut core.profiles.selected_mut().buttons),
                Tab::Lighting => lighting_panel::show(ui, &mut core.profiles.selected_mut().lighting),
                Tab::Profiles => self.profiles.show(ui, core),
                Tab::Settings => settings_panel::show(ui, core),
            });
        });
    }
}

fn header(ui: &mut Ui, core: &mut Core) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Model D Wireless").size(18.0).strong());
        if core.is_demo {
            ui.label(RichText::new("DEMO, NO REAL MOUSE").color(egui::Color32::BLACK).background_color(ACCENT));
        }
        match core.device.link {
            Some(link) => ui.colored_label(GOOD, link.label()),
            None => ui.colored_label(BAD, "Not connected"),
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| profile_picker(ui, core));
    });
}

fn profile_picker(ui: &mut Ui, core: &mut Core) {
    let mut chosen = core.profiles.selected_index();
    ComboBox::from_id_salt("profile").width(220.0).selected_text(&core.profiles.selected().name).show_ui(ui, |ui| {
        for (i, profile) in core.profiles.all().iter().enumerate() {
            ui.selectable_value(&mut chosen, i, &profile.name);
        }
    });
    ui.label("Profile");
    if chosen != core.profiles.selected_index() {
        core.save();
        core.profiles.select(chosen);
        core.save();
    }
}

fn footer(ui: &mut Ui, core: &mut Core, tab: Tab) {
    ui.horizontal(|ui| {
        // An "apply" button next to the preferences would look like it saves them.
        if tab == Tab::Settings {
            match core.message.as_ref().filter(|message| message.is_error) {
                Some(message) => ui.colored_label(BAD, &message.text),
                None => ui.weak("These preferences are saved by themselves and do not change the mouse."),
            };
            return;
        }
        if let Some(section) = tab.section() {
            apply_button(ui, core, &format!("Apply {}", section.label()), &[section], true);
        }
        apply_button(ui, core, "Apply whole profile", &Section::ALL, tab.section().is_none());

        let obstacle = tab.section().and_then(|section| core.apply_obstacle(&[section]));
        if core.device.busy {
            ui.spinner();
            ui.label("Sending...");
        } else if let Some(message) = &core.message {
            let color = if message.is_error { BAD } else { GOOD };
            ui.add(egui::Label::new(RichText::new(&message.text).color(color)).truncate());
        } else if let Some(obstacle) = obstacle {
            ui.colored_label(BAD, obstacle);
        } else {
            let slot = core.profiles.selected().slot.number();
            ui.weak(format!("Applying replaces what the mouse has in slot {slot}. Until then nothing changes."));
        }
    });
}

fn apply_button(ui: &mut Ui, core: &mut Core, label: &str, sections: &[Section], is_main: bool) {
    let obstacle = core.apply_obstacle(sections);
    let button = match is_main {
        true => Button::new(RichText::new(label).strong().color(egui::Color32::BLACK)).fill(ACCENT),
        false => Button::new(label),
    };
    let response = ui.add_enabled(obstacle.is_none(), button);
    if let Some(obstacle) = obstacle {
        response.on_disabled_hover_text(obstacle);
    } else if response.clicked() {
        core.apply(sections);
    }
}
