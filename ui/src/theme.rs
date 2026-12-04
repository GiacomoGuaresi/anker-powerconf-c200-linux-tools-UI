//! The look of the application: neutral surfaces with a single accent colour.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Theme};

pub const ACCENT: Color32 = Color32::from_rgb(0, 160, 233);
pub const WARNING: Color32 = Color32::from_rgb(214, 137, 16);
pub const ERROR: Color32 = Color32::from_rgb(214, 69, 65);

pub const OK: Color32 = Color32::from_rgb(52, 168, 83);

/// Text size of dialog titles, of the camera name and of the page in view.
pub const TITLE_SIZE: f32 = 15.0;
/// Text size of the message shown in place of the controls.
pub const HEADLINE_SIZE: f32 = 18.0;
pub const DIALOG_WIDTH: f32 = 320.0;
/// For dialogs with longer rows.
pub const WIDE_DIALOG_WIDTH: f32 = 340.0;
/// Space between the text of a dialog and its buttons.
pub const DIALOG_GAP: f32 = 6.0;
/// The strip of icons that chooses the page.
pub const RAIL_WIDTH: f32 = 56.0;
/// The side of a button of the rail, and the size of its icon.
pub const RAIL_BUTTON: f32 = 40.0;
pub const RAIL_ICON: f32 = 20.0;
/// The panel with the camera, the profile and the page in view.
pub const PANEL_WIDTH: f32 = 320.0;
/// The narrowest the video may be beside the panel; below it goes above it.
pub const MIN_VIDEO_WIDTH: f32 = 320.0;
/// Width the video is given in a new window.
pub const VIDEO_WIDTH: f32 = 824.0;
/// What is behind the video, and in its place while the camera is off.
pub const VIDEO_BACKGROUND: Color32 = Color32::from_gray(14);

/// The surface of a card, which stands out from the panel behind it.
pub fn card_fill(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_gray(36)
    } else {
        Color32::WHITE
    }
}

pub fn apply(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            let radius = CornerRadius::same(6);

            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.spacing.slider_width = 150.0;
            style.spacing.interact_size.y = 24.0;

            let visuals = &mut style.visuals;
            visuals.selection.bg_fill = ACCENT;
            visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            visuals.hyperlink_color = ACCENT;
            visuals.slider_trailing_fill = true;
            visuals.window_corner_radius = CornerRadius::same(10);
            visuals.menu_corner_radius = radius;
            for widget in [
                &mut visuals.widgets.noninteractive,
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.corner_radius = radius;
            }
        });
    }
}
