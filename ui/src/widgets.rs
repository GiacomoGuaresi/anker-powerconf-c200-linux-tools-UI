//! Widgets egui does not provide out of the box.

use eframe::egui::{
    self, pos2, vec2, Align, Color32, Key, Layout, Response, RichText, Sense, Stroke, StrokeKind, Ui,
};

use crate::theme;

/// An on/off switch.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let size = vec2(38.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());

    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let visuals = ui.visuals();
        // Darker than the other widgets on a light theme, to show on a white card.
        let off_colour = if visuals.dark_mode {
            visuals.widgets.inactive.bg_fill
        } else {
            Color32::from_gray(180)
        };
        let mut track = lerp_colour(off_colour, theme::ACCENT, how_on);
        let mut knob = Color32::WHITE;
        if !ui.is_enabled() {
            track = track.gamma_multiply(0.4);
            knob = knob.gamma_multiply(0.6);
        }

        let radius = rect.height() / 2.0;
        ui.painter().rect_filled(rect, radius, track);
        if response.has_focus() {
            // Drawn clear of the track so it shows on the accent colour too.
            let ring = Stroke::new(1.5, visuals.strong_text_color());
            ui.painter()
                .rect_stroke(rect.expand(2.0), radius + 2.0, ring, StrokeKind::Outside);
        } else if response.hovered() {
            ui.painter().rect_stroke(
                rect,
                radius,
                visuals.widgets.hovered.bg_stroke,
                StrokeKind::Outside,
            );
        }
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter()
            .circle_filled(pos2(x, rect.center().y), radius - 3.0, knob);
    }

    response
}

/// A row of choices where exactly one is in effect, joined in one track that
/// takes the width there is. Returns the position of the choice that was clicked.
pub fn segmented(ui: &mut Ui, labels: &[impl AsRef<str>], selected: Option<usize>) -> Option<usize> {
    const MARGIN: f32 = 2.0;
    const GAP: f32 = 2.0;
    let count = labels.len().max(1) as f32;
    let each = ((ui.available_width() - 2.0 * MARGIN - GAP * (count - 1.0)) / count).floor();

    let mut clicked = None;
    egui::Frame::new()
        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
        .corner_radius(7)
        .inner_margin(MARGIN)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let spacing = ui.spacing_mut();
                spacing.item_spacing.x = GAP;
                spacing.button_padding = vec2(4.0, 2.0);

                for (index, label) in labels.iter().enumerate() {
                    let button = if selected == Some(index) {
                        primary_button(label.as_ref())
                    } else {
                        egui::Button::new(label.as_ref()).frame_when_inactive(false)
                    };
                    let button = button.corner_radius(5).min_size(vec2(each, 22.0));
                    if ui.add(button).clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

/// A surface that sets a group of controls apart from the panel.
pub fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let visuals = ui.visuals();
    let outline = if visuals.dark_mode {
        Stroke::NONE
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    egui::Frame::new()
        .fill(theme::card_fill(visuals))
        .stroke(outline)
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// A square button of the rail, showing only an icon. `name` says what it is
/// to who cannot see it.
pub fn rail_button(ui: &mut Ui, icon: char, name: &str, selected: bool) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(theme::RAIL_BUTTON, theme::RAIL_BUTTON), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name));

    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let (fill, colour) = if selected {
            (theme::ACCENT.gamma_multiply(0.18), theme::ACCENT)
        } else if response.hovered() || response.has_focus() {
            (visuals.widgets.hovered.weak_bg_fill, visuals.strong_text_color())
        } else {
            (Color32::TRANSPARENT, visuals.text_color())
        };
        ui.painter().rect_filled(rect, 8.0, fill);
        if response.has_focus() {
            let ring = Stroke::new(1.5, theme::ACCENT);
            ui.painter().rect_stroke(rect, 8.0, ring, StrokeKind::Inside);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(theme::RAIL_ICON),
            colour,
        );
    }
    response
}

/// The side of a button drawn over the video.
pub const OVERLAY_BUTTON: f32 = 34.0;

/// A button over the video: an icon on a dark disc that shows on any picture.
/// `name` says what it is to who cannot see it.
pub fn overlay_button(ui: &mut Ui, icon: char, name: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(OVERLAY_BUTTON, OVERLAY_BUTTON), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name));

    if ui.is_rect_visible(rect) {
        let fill = if selected {
            theme::ACCENT
        } else if response.hovered() || response.has_focus() {
            Color32::from_black_alpha(220)
        } else {
            Color32::from_black_alpha(150)
        };
        ui.painter().rect_filled(rect, 8.0, fill);
        if response.has_focus() {
            let ring = Stroke::new(1.5, Color32::WHITE);
            ui.painter().rect_stroke(rect, 8.0, ring, StrokeKind::Inside);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(17.0),
            Color32::WHITE,
        );
    }
    response
}

/// The side of a button that shows only an icon.
pub const ICON_BUTTON: f32 = 22.0;

/// A small button without a frame, showing only an icon.
pub fn icon_button<'a>(icon: char) -> egui::Button<'a> {
    egui::Button::new(RichText::new(icon).size(15.0))
        .frame_when_inactive(false)
        .min_size(vec2(ICON_BUTTON, ICON_BUTTON))
}

/// The button for what a dialog is about.
pub fn primary_button<'a>(text: &str) -> egui::Button<'a> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(theme::ACCENT)
}

/// The button for something that cannot be undone.
pub fn danger_button<'a>(text: &str) -> egui::Button<'a> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(theme::ERROR)
}

pub fn dialog_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).strong().size(theme::TITLE_SIZE));
}

/// Asks a question with one action and a way out. Gives `Some(true)` when
/// the action is chosen and `Some(false)` when the dialog is dismissed.
pub fn confirm(
    ctx: &egui::Context,
    id: &'static str,
    title: &str,
    body: &str,
    action: egui::Button<'_>,
) -> Option<bool> {
    let modal = egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_width(theme::DIALOG_WIDTH);
        dialog_title(ui, title);
        ui.label(body);
        ui.add_space(theme::DIALOG_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let confirmed = ui.add(action).clicked();
            let cancelled = ui.button("Cancel").clicked();
            (confirmed, cancelled)
        })
        .inner
    });

    let (confirmed, cancelled) = modal.inner;
    if confirmed {
        Some(true)
    } else if cancelled || modal.should_close() {
        Some(false)
    } else {
        None
    }
}

fn lerp_colour(from: Color32, to: Color32, t: f32) -> Color32 {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
    )
}

/// One axis of the pan/tilt pad.
#[derive(Clone, Copy)]
pub struct Axis {
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
}

impl Axis {
    fn fraction(&self) -> f32 {
        if self.max == self.min {
            return 0.5;
        }
        (self.value - self.min) as f32 / (self.max - self.min) as f32
    }

    /// The value at `fraction` of the range, snapped to the control's step.
    pub fn snapped(&self, fraction: f32) -> i32 {
        let raw = self.min as f32 + fraction.clamp(0.0, 1.0) * (self.max - self.min) as f32;
        let step = self.step.max(1);
        let steps = ((raw - self.min as f32) / step as f32).round() as i32;
        (self.min + steps * step).clamp(self.min, self.max)
    }
}

/// The widest the pan/tilt pad gets.
const PAD_WIDTH: f32 = 200.0;

/// A rectangle with a draggable dot: horizontal position is pan, vertical is
/// tilt. Returns the new values while the dot is being moved.
pub fn pan_tilt_pad(ui: &mut Ui, pan: Axis, tilt: Axis) -> Option<(i32, i32)> {
    let width = ui.available_width().min(PAD_WIDTH);
    let (rect, response) = ui.allocate_exact_size(vec2(width, width * 9.0 / 16.0), Sense::click_and_drag());
    let enabled = ui.is_enabled();
    let visuals = ui.visuals();

    let fill = visuals.extreme_bg_color;
    let line = visuals.widgets.noninteractive.bg_stroke.color;
    let painter = ui.painter_at(rect);
    painter.rect(rect, 6.0, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    painter.line_segment([rect.center_top(), rect.center_bottom()], Stroke::new(1.0, line));
    painter.line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, line));

    let inner = rect.shrink(8.0);
    let dot = pos2(
        egui::lerp(inner.left()..=inner.right(), pan.fraction()),
        // Tilt grows upwards, screen coordinates grow downwards.
        egui::lerp(inner.bottom()..=inner.top(), tilt.fraction()),
    );
    let colour = if enabled { theme::ACCENT } else { line };
    painter.circle_filled(dot, 7.0, colour);
    painter.circle_stroke(dot, 7.0, Stroke::new(1.5, Color32::WHITE));

    if !enabled {
        return None;
    }

    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if response.has_focus() {
        painter.rect_stroke(rect, 6.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
        // The arrows move the picture instead of the focus.
        let arrows = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));

        let presses = |key| ui.input(|input| input.num_presses(key)) as i32;
        let right = presses(Key::ArrowRight) - presses(Key::ArrowLeft);
        let up = presses(Key::ArrowUp) - presses(Key::ArrowDown);
        if right != 0 || up != 0 {
            let moved =
                |axis: Axis, steps: i32| (axis.value + steps * axis.step.max(1)).clamp(axis.min, axis.max);
            let target = (moved(pan, right), moved(tilt, up));
            return (target != (pan.value, tilt.value)).then_some(target);
        }
    }

    let pointer = response.interact_pointer_pos()?;
    let new_pan = pan.snapped((pointer.x - inner.left()) / inner.width());
    let new_tilt = tilt.snapped((inner.bottom() - pointer.y) / inner.height());
    ((new_pan, new_tilt) != (pan.value, tilt.value)).then_some((new_pan, new_tilt))
}

#[cfg(test)]
mod tests {
    use super::Axis;

    #[test]
    fn snaps_to_the_step() {
        let axis = Axis {
            value: 0,
            min: -36000,
            max: 36000,
            step: 3600,
        };
        assert_eq!(axis.snapped(0.0), -36000);
        assert_eq!(axis.snapped(1.0), 36000);
        assert_eq!(axis.snapped(0.5), 0);
        assert_eq!(axis.snapped(0.52), 0);
        assert_eq!(axis.snapped(0.54), 3600);
        assert_eq!(axis.snapped(7.0), 36000);
    }
}
