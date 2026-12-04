//! What the window says about something that just happened: a confirmation,
//! a warning or an error, shown for a while over the video.

use super::*;

/// How long each kind of notice stays, unless it is dismissed first.
const INFO_TIME: Duration = Duration::from_secs(4);
const WARNING_TIME: Duration = Duration::from_secs(8);
const ERROR_TIME: Duration = Duration::from_secs(12);
/// The widest a notice gets, and how far it keeps from the edges.
const WIDTH: f32 = 420.0;
const MARGIN: f32 = 16.0;

pub(super) enum Level {
    Info,
    Warning,
    Error,
}

pub(super) struct Notice {
    level: Level,
    text: String,
    expires: Instant,
}

impl App {
    fn say(&mut self, level: Level, text: String, time: Duration) {
        self.notice = Some(Notice {
            level,
            text,
            expires: Instant::now() + time,
        });
    }

    pub(super) fn fail(&mut self, text: String) {
        self.say(Level::Error, text, ERROR_TIME);
    }

    pub(super) fn warn(&mut self, text: String) {
        self.say(Level::Warning, text, WARNING_TIME);
    }

    /// Confirms something the user did.
    pub(super) fn notice(&mut self, text: String) {
        self.say(Level::Info, text, INFO_TIME);
    }

    /// Takes back a complaint that no longer holds; a confirmation stays.
    pub(super) fn settle(&mut self) {
        if matches!(&self.notice, Some(notice) if !matches!(notice.level, Level::Info)) {
            self.notice = None;
        }
    }

    /// Draws the notice over the video, or over the panel when the video is hidden.
    pub(super) fn show_notice(&mut self, ctx: &egui::Context) {
        let Some(notice) = &self.notice else {
            return;
        };
        match notice.expires.checked_duration_since(Instant::now()) {
            Some(left) if !left.is_zero() => ctx.request_repaint_after(left),
            _ => {
                self.notice = None;
                return;
            }
        }

        let within = self.video_area.unwrap_or_else(|| ctx.content_rect());
        let colour = match notice.level {
            Level::Info => theme::OK,
            Level::Warning => theme::WARNING,
            Level::Error => theme::ERROR,
        };
        let dismissed = egui::Area::new(egui::Id::unique("notice"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(within.center_bottom() - egui::vec2(0.0, MARGIN))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .show(ui, |ui| {
                        ui.set_max_width((within.width() - 2.0 * MARGIN).min(WIDTH));
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 18.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, colour);

                            // The button first, against the right edge; the text wraps in what is left.
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().button_padding = egui::vec2(2.0, 2.0);
                                let close = ui.add(widgets::icon_button(icons::CLOSE));
                                let dismissed = close.on_hover_text("Dismiss").clicked();
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(egui::Label::new(RichText::new(&notice.text).strong()).wrap());
                                });
                                dismissed
                            })
                            .inner
                        })
                        .inner
                    })
                    .inner
            })
            .inner;
        if dismissed {
            self.notice = None;
        }
    }
}
