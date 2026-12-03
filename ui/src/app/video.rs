//! The video beside the controls and the size of the window that holds it.

use super::*;

impl App {
    /// Turns the video from the camera on or off.
    pub(super) fn toggle_preview(&mut self, ctx: &egui::Context) {
        self.set_fullscreen(ctx, false);
        self.preview_on = !self.preview_on;
        self.geometry.preview = self.preview_on;
        if self.preview_on {
            self.set_compact(ctx, false);
        }
    }

    /// Hides or shows the video area; the window follows with its width.
    pub(super) fn set_compact(&mut self, ctx: &egui::Context, compact: bool) {
        if self.geometry.compact == compact {
            return;
        }
        // Without its area the video would use the camera for nothing.
        if compact && self.preview_on {
            self.toggle_preview(ctx);
        }
        self.geometry.compact = compact;
        // Until the window has its new width, the old one belongs to the other state.
        self.geometry_hold = Instant::now() + RESIZE_TIME;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(self.geometry.size().into()));
    }

    /// Follows the size of the window and writes it down once it stops changing.
    pub(super) fn track_geometry(&mut self, ctx: &egui::Context) {
        if !self.remember_geometry {
            return;
        }
        // A maximised window says nothing about the size to open with.
        let filling = ctx.input(|input| {
            let viewport = input.viewport();
            viewport.maximized == Some(true) || viewport.fullscreen == Some(true)
        });
        if !filling && Instant::now() >= self.geometry_hold {
            let size = ctx.content_rect().size();
            self.geometry.height = size.y;
            if self.geometry.compact {
                self.geometry.width = size.x;
            } else {
                self.geometry.wide_width = size.x;
            }
        }

        if self.geometry == self.geometry_saved {
            self.geometry_changed = None;
            return;
        }
        match self.geometry_changed {
            Some((geometry, since)) if geometry == self.geometry => {
                match RESIZE_TIME.checked_sub(since.elapsed()) {
                    Some(left) => ctx.request_repaint_after(left),
                    None => self.save_geometry(),
                }
            }
            _ => {
                self.geometry_changed = Some((self.geometry, Instant::now()));
                ctx.request_repaint_after(RESIZE_TIME);
            }
        }
    }

    pub(super) fn save_geometry(&mut self) {
        self.geometry_changed = None;
        if self.remember_geometry && self.geometry != self.geometry_saved {
            // Not worth a message: the window only opens at its usual size next time.
            if let Err(error) = crate::window::save(&self.geometry) {
                eprintln!("{error}");
            }
            self.geometry_saved = self.geometry;
        }
    }

    /// Starts, restarts or stops the capture so it follows the switch and the camera.
    pub(super) fn sync_preview(&mut self, ctx: &egui::Context) {
        let device = self.dump.as_ref().map(|dump| dump.device.as_str());
        let wanted = if self.preview_on { device } else { None };

        if self.preview.as_ref().map(Preview::device) != wanted {
            // Dropping the old capture releases the camera before the new one opens it.
            self.preview = None;
            self.texture = None;
            if let Some(device) = wanted {
                let ctx = ctx.clone();
                self.preview = Some(Preview::start(device, move || ctx.request_repaint()));
            }
        }

        if let Some(frame) = self.preview.as_ref().and_then(Preview::take_frame) {
            match &mut self.texture {
                Some(texture) => texture.set(frame, egui::TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("preview", frame, egui::TextureOptions::LINEAR)),
            }
        }
    }

    pub(super) fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if self.fullscreen != on {
            self.fullscreen = on;
            // The size of the screen is not one to remember.
            self.geometry_hold = Instant::now() + RESIZE_TIME;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
    }

    pub(super) fn video(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        self.video_area = Some(area);
        ui.painter().rect_filled(area, 0.0, theme::VIDEO_BACKGROUND);
        if !self.preview_on {
            self.video_off(ui, area);
            return;
        }

        // Declared first, so the buttons drawn over the video take their own clicks.
        let surface = ui.interact(area, ui.scope_id().with("video"), egui::Sense::click());
        if surface.double_clicked() {
            self.set_fullscreen(ui.ctx(), !self.fullscreen);
        }
        let pointed = ui.rect_contains_pointer(area);

        let error = self.preview.as_ref().and_then(Preview::error);
        if let Some(error) = error {
            ui.vertical_centered(|ui| {
                ui.add_space(area.height() * 0.4);
                ui.label(RichText::new(error).color(Color32::WHITE));
                ui.label(RichText::new("The controls keep working without the video.").color(Color32::GRAY));
                if ui.button("Try again").clicked() {
                    self.preview = None;
                }
            });
            return;
        }

        let Some(texture) = &self.texture else {
            ui.vertical_centered(|ui| {
                ui.add_space(area.height() * 0.4);
                if self.dump.is_some() {
                    ui.spinner();
                } else {
                    ui.label(RichText::new("No camera connected").color(Color32::GRAY));
                }
            });
            return;
        };

        // The largest rectangle with the video's proportions that fits the area.
        let size = texture.resolution_vec2();
        let scale = (area.width() / size.x).min(area.height() / size.y);
        let rect = egui::Rect::from_center_size(area.center(), size * scale);
        let mut picture = egui::Image::new(texture);
        if self.mirrored {
            picture = picture.uv(egui::Rect::from_min_max(
                egui::pos2(1.0, 0.0),
                egui::pos2(0.0, 1.0),
            ));
        }
        picture.paint_at(ui, rect);

        if self.grid {
            let line = egui::Stroke::new(1.0, Color32::from_white_alpha(110));
            for third in [1.0 / 3.0, 2.0 / 3.0] {
                let x = egui::lerp(rect.left()..=rect.right(), third);
                let y = egui::lerp(rect.top()..=rect.bottom(), third);
                ui.painter()
                    .line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], line);
                ui.painter()
                    .line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], line);
            }
        }

        if let Some(preview) = &self.preview {
            let text = format!("{}×{} · {:.0} fps", size.x, size.y, preview.fps());
            ui.painter().text(
                rect.left_top() + egui::vec2(8.0, 6.0),
                egui::Align2::LEFT_TOP,
                text,
                egui::FontId::proportional(11.0),
                Color32::from_white_alpha(170),
            );
        }

        if pointed {
            self.video_tools(ui, area);
        }
    }

    /// What takes the place of the video while the camera is not sending any.
    fn video_off(&mut self, ui: &mut Ui, area: egui::Rect) {
        ui.vertical_centered(|ui| {
            ui.add_space((area.height() * 0.36).floor());
            ui.label(RichText::new(icons::VIDEO_OFF).size(40.0).color(Color32::GRAY));
            if self.dump.is_none() {
                ui.label(RichText::new("No camera connected").color(Color32::GRAY));
                return;
            }
            ui.label(
                RichText::new("The camera is off")
                    .color(Color32::WHITE)
                    .size(theme::TITLE_SIZE),
            );
            ui.label(RichText::new("The controls work without the video.").color(Color32::GRAY));
            ui.add_space(4.0);

            let hint = format!(
                "Show the video from the camera ({})",
                ui.ctx().format_shortcut(&PREVIEW)
            );
            let turn_on = ui.add(widgets::primary_button("Turn on the camera"));
            if turn_on.on_hover_text(hint).clicked() {
                self.toggle_preview(ui.ctx());
            }
        });
    }

    /// The buttons that appear along the bottom of the video while the pointer is on it.
    pub(super) fn video_tools(&mut self, ui: &mut Ui, area: egui::Rect) {
        const MARGIN: f32 = 10.0;
        let strip = egui::Rect::from_min_max(
            egui::pos2(
                area.left() + MARGIN,
                area.bottom() - MARGIN - widgets::OVERLAY_BUTTON,
            ),
            egui::pos2(area.right() - MARGIN, area.bottom() - MARGIN),
        );
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center)),
        );
        tools.spacing_mut().item_spacing.x = 6.0;

        let (icon, name) = if self.fullscreen {
            (icons::LEAVE_FULL_SCREEN, "Leave full screen")
        } else {
            (icons::FULL_SCREEN, "Full screen")
        };
        let hint = format!("{name} (double-click the video, or F)");
        if widgets::overlay_button(&mut tools, icon, name, false)
            .on_hover_text(hint)
            .clicked()
        {
            self.set_fullscreen(ui.ctx(), !self.fullscreen);
        }
        if widgets::overlay_button(&mut tools, icons::MIRROR, "Mirror", self.mirrored)
            .on_hover_text("Flip the picture in this window only, like a mirror")
            .clicked()
        {
            self.mirrored = !self.mirrored;
        }
        if widgets::overlay_button(&mut tools, icons::GRID, "Grid", self.grid)
            .on_hover_text("Show the lines of the rule of thirds")
            .clicked()
        {
            self.grid = !self.grid;
        }

        // Apart from the rest, against the other edge.
        tools.with_layout(Layout::left_to_right(Align::Center), |tools| {
            let hint = format!("Turn off the camera ({})", tools.ctx().format_shortcut(&PREVIEW));
            if widgets::overlay_button(tools, icons::VIDEO_OFF, "Turn off the camera", false)
                .on_hover_text(hint)
                .clicked()
            {
                self.toggle_preview(tools.ctx());
            }
        });
    }
}
