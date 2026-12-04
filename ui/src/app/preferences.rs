//! The settings shared with the tray process and their dialog.

use super::*;

impl App {
    /// Keeps the settings file and the window in step, in both directions.
    pub(super) fn sync_settings(&mut self) {
        // Changes made from the tray: another profile was applied there.
        if self.settings_checked.elapsed() >= SETTINGS_CHECK {
            self.settings_checked = Instant::now();
            let modified = settings::modified();
            if modified != self.settings_seen {
                self.settings_seen = modified;
                self.settings = settings::load();
                let name = self.settings.active_profile.clone();
                if name != self.active.as_ref().map(|profile| profile.name.clone()) {
                    self.active = name.and_then(|name| profiles::load(&self.profile_directory, &name).ok());
                    self.profiles = profiles::list(&self.profile_directory);
                }
            }
        }

        // Changes made here: the profile in use is recorded for the tray.
        let name = self.active.as_ref().map(|profile| profile.name.clone());
        if name != self.settings.active_profile {
            self.settings.active_profile = name;
            self.save_settings();
        }
    }

    pub(super) fn save_settings(&mut self) {
        if let Err(error) = settings::save(&self.settings) {
            self.fail(error);
        }
        self.settings_seen = settings::modified();
    }

    pub(super) fn settings_dialog(&mut self, ui: &mut Ui) {
        self.finish_login_request();
        if !self.settings_dialog {
            return;
        }
        let before = self.settings.clone();
        let mut start_at_login = self.start_at_login;

        let modal = egui::Modal::new(egui::Id::unique("settings")).show(ui.ctx(), |ui| {
            ui.set_width(theme::WIDE_DIALOG_WIDTH);
            ui.label(RichText::new("Settings").strong().size(theme::TITLE_SIZE));
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Theme");
                let themes = [
                    settings::Theme::System,
                    settings::Theme::Light,
                    settings::Theme::Dark,
                ];
                let selected = themes.iter().position(|&theme| theme == self.settings.theme);
                if let Some(index) = widgets::segmented(ui, &["System", "Light", "Dark"], selected) {
                    self.settings.theme = themes[index];
                }
            });
            ui.checkbox(
                &mut self.settings.close_to_tray,
                "Keep running in the tray when the window is closed",
            );
            ui.checkbox(
                &mut self.settings.auto_restore,
                "Apply the profile in use when the camera is connected",
            );
            ui.add_enabled(
                self.login_request.is_none(),
                egui::Checkbox::new(&mut start_at_login, "Start in the tray at login"),
            );

            ui.add_space(theme::DIALOG_GAP);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.button("Close").clicked()
            })
            .inner
        });

        if self.settings != before {
            ui.ctx().set_theme(theme_preference(self.settings.theme));
            self.save_settings();
        }
        if start_at_login != self.start_at_login && self.login_request.is_none() {
            if crate::flatpak::app_id().is_some() {
                // The desktop may ask the user first, so the answer is awaited
                // on a thread and picked up by `finish_login_request`.
                let (sender, receiver) = std::sync::mpsc::channel();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = sender.send(crate::flatpak::request_autostart(start_at_login));
                    ctx.request_repaint();
                });
                self.login_request = Some(receiver);
                self.start_at_login = start_at_login;
            } else {
                match settings::set_start_at_login(start_at_login) {
                    Ok(()) => self.start_at_login = start_at_login,
                    Err(error) => self.fail(error),
                }
            }
        }
        if modal.inner || modal.should_close() {
            self.settings_dialog = false;
        }
    }

    /// Records the desktop's answer to a request to start at login.
    pub(super) fn finish_login_request(&mut self) {
        let Some(receiver) = &self.login_request else {
            return;
        };
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("The request was lost.".to_owned()),
        };
        self.login_request = None;
        match answer {
            Ok(granted) => {
                self.start_at_login = granted;
                self.settings.start_at_login = granted;
                self.save_settings();
            }
            Err(error) => {
                self.start_at_login = self.settings.start_at_login;
                self.fail(error);
            }
        }
    }

    pub(super) fn open_settings(&mut self) {
        self.start_at_login = settings::starts_at_login();
        self.settings_dialog = true;
    }
}
