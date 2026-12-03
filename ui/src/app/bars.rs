//! The bars around the controls and what takes their place without a camera.

use super::*;

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PowerConf C200").strong().size(theme::TITLE_SIZE));

            if self.devices.len() > 1 {
                let current = self
                    .dump
                    .as_ref()
                    .map(|dump| dump.device.clone())
                    .unwrap_or_default();
                // Two cameras of the same model are told apart by their device.
                let label = |device: &Device| {
                    let name = device.short_name();
                    let twins = self.devices.iter().filter(|other| other.short_name() == name);
                    if twins.count() > 1 {
                        format!("{name} · {}", device.path)
                    } else {
                        name.to_owned()
                    }
                };
                let selected = self
                    .devices
                    .iter()
                    .find(|device| device.path == current)
                    .map_or_else(|| current.clone(), label);
                egui::ComboBox::from_id_salt("device")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for device in &self.devices {
                            if ui
                                .selectable_label(device.path == current, label(device))
                                .on_hover_text(&device.path)
                                .clicked()
                            {
                                self.backend.send(Request::SelectDevice(device.path.clone()));
                            }
                        }
                    });
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = format!("Settings ({})", ui.ctx().format_shortcut(&SETTINGS));
                if ui.button("⚙ Settings").on_hover_text(hint).clicked() {
                    self.open_settings();
                }

                let hint = if self.preview_on {
                    "Hide the video and release the camera"
                } else {
                    "Show the video from the camera"
                };
                let hint = format!("{hint} ({})", ui.ctx().format_shortcut(&PREVIEW));
                let button = egui::Button::new("▶ Preview").selected(self.preview_on);
                if ui.add(button).on_hover_text(hint).clicked() {
                    self.toggle_preview(ui.ctx());
                }
            });
        });
    }

    pub(super) fn status_bar(&self, ui: &mut Ui) {
        let colour = match self.status.level {
            Level::Info => ui.visuals().weak_text_color(),
            Level::Warning => theme::WARNING,
            Level::Error => theme::ERROR,
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status.text).color(colour).small());

            // Quick writes pass unnoticed; only a camera that takes its time shows.
            if let Some(since) = self.writing_since {
                match SLOW_WRITE.checked_sub(since.elapsed()) {
                    Some(left) => ui.ctx().request_repaint_after(left),
                    None => {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(egui::Spinner::new().size(10.0))
                                .on_hover_text("Sending the changes to the camera");
                        });
                    }
                }
            }
        });
    }

    /// Shown in place of the controls: what is wrong and how to put it right.
    pub(super) fn no_camera(&self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            let title =
                |ui: &mut Ui, text: &str| ui.label(RichText::new(text).size(theme::HEADLINE_SIZE).strong());

            match &self.problem {
                None => {
                    title(ui, "No camera found");
                    ui.label("Connect your Anker PowerConf C200.");
                    ui.add_space(8.0);
                    ui.spinner();
                }
                Some(Problem::PermissionDenied(_)) => {
                    title(ui, "No permission to use the camera");
                    ui.label("The camera is connected, but your user may not open it.");
                    ui.label("Add yourself to the video group, then log out and back in:");
                    ui.add_space(4.0);
                    copyable(ui, "sudo usermod -aG video $USER");
                    ui.add_space(8.0);
                    ui.weak("The window keeps checking on its own.");
                }
                Some(Problem::ToolMissing { path, error }) => {
                    title(ui, "The camera tool cannot be started");
                    ui.label("The window talks to the camera through a command-line tool:");
                    ui.add_space(4.0);
                    ui.label(RichText::new(path.display().to_string()).monospace());
                    ui.label(RichText::new(error).color(theme::ERROR).small());
                    ui.add_space(4.0);
                    ui.label("Install the application again, or set C200_CLI to where the tool is.");
                }
                Some(Problem::Other(error)) => {
                    title(ui, "The camera does not answer");
                    ui.label(RichText::new(error).color(theme::ERROR));
                    ui.add_space(8.0);
                    if ui.button("Try again").clicked() {
                        self.backend.send(Request::Refresh);
                    }
                }
            }
        });
    }
}

/// A command in a box, with a button that puts it on the clipboard.
fn copyable(ui: &mut Ui, command: &str) {
    ui.label(RichText::new(command).monospace());
    if ui.button("Copy").clicked() {
        ui.ctx().copy_text(command.to_owned());
    }
}
