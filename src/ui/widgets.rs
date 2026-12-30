//! Colors and pieces shared by the panels.

use eframe::egui::{self, Align, Color32, ComboBox, Layout, RichText, Ui};
use glorious_control::features::rgb::Rgb;

pub const ACCENT: Color32 = Color32::from_rgb(255, 176, 32);
pub const GOOD: Color32 = Color32::from_rgb(110, 210, 130);
pub const BAD: Color32 = Color32::from_rgb(255, 110, 100);

const LABEL_WIDTH: f32 = 170.0;

pub fn set_style(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    context.send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));
    context.all_styles_mut(|style| {
        style.animation_time = 0.0;
        style.spacing.item_spacing = [8.0, 8.0].into();
        style.spacing.button_padding = [10.0, 5.0].into();
        style.spacing.interact_size.y = 28.0;
        style.spacing.slider_width = 260.0;
        for font in style.text_styles.values_mut() {
            font.size *= 1.1;
        }
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::from_rgb(20, 22, 27);
        visuals.faint_bg_color = Color32::from_rgb(30, 33, 40);
        visuals.selection.bg_fill = Color32::from_rgb(110, 74, 10);
        visuals.selection.stroke.color = ACCENT;
        visuals.hyperlink_color = ACCENT;
    });
}

/// A titled box as wide as the space there is.
pub fn card<R>(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let fill = ui.visuals().faint_bg_color;
    let inner = egui::Frame::new().fill(fill).corner_radius(8).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().size(16.0));
        ui.add_space(4.0);
        contents(ui)
    });
    ui.add_space(4.0);
    inner.inner
}

/// A label with its control on the right, aligned with the other rows.
pub fn row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let size = [LABEL_WIDTH, ui.spacing().interact_size.y].into();
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(size.x);
            ui.label(label);
        });
        control(ui)
    })
    .inner
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).weak()).wrap());
}

pub fn choose<T: Copy + PartialEq>(ui: &mut Ui, id: &str, value: &mut T, all: &[T], label: fn(T) -> &'static str) {
    ComboBox::from_id_salt(id).width(230.0).selected_text(label(*value)).show_ui(ui, |ui| {
        for &option in all {
            ui.selectable_value(value, option, label(option));
        }
    });
}

pub fn edit_color(ui: &mut Ui, color: &mut Rgb) {
    ui.color_edit_button_srgb(&mut color.0);
}
