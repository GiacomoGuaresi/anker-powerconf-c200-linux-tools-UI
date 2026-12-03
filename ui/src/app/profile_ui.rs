//! The profile in use, the list of the saved ones and the dialogs about them.

use super::*;

/// Asks for a profile name, to save a new one or rename an existing one.
pub(super) struct NameDialog {
    /// The profile being renamed; none when saving a new one.
    target: Option<String>,
    text: String,
    error: Option<String>,
    opened: bool,
}

impl NameDialog {
    pub(super) fn new(target: Option<String>) -> Self {
        Self {
            text: target.clone().unwrap_or_default(),
            target,
            error: None,
            opened: false,
        }
    }
}

impl App {
    pub(super) fn apply_profile(&mut self, name: &str) {
        let Some(dump) = self.dump.take() else {
            return;
        };
        match profiles::load(&self.profile_directory, name) {
            Ok(profile) => {
                let plan = profiles::plan(&profile, &dump);
                for write in plan.writes {
                    self.write(write);
                }
                if plan.skipped.is_empty() {
                    self.notice(format!("Profile “{name}” applied"));
                } else {
                    self.warn(format!(
                        "Profile “{name}” applied, except: {}",
                        plan.skipped.join(", ")
                    ));
                }
                self.active = Some(profile);
            }
            Err(error) => {
                self.fail(error);
                self.profiles = profiles::list(&self.profile_directory);
            }
        }
        self.dump = Some(dump);
    }

    /// Stores the current settings under `name`, which becomes the profile in use.
    pub(super) fn save_profile(&mut self, name: &str) -> Result<(), String> {
        let Some(dump) = &self.dump else {
            return Err("No camera connected".into());
        };
        let profile = profiles::capture(name, dump, |control| self.known_value(control));
        profiles::save(&self.profile_directory, &profile)?;
        self.profiles = profiles::list(&self.profile_directory);
        self.notice(format!("Profile “{name}” saved"));
        self.active = Some(profile);
        Ok(())
    }

    pub(super) fn profile_modified(&self) -> bool {
        match (&self.active, &self.dump) {
            (Some(profile), Some(dump)) => {
                profiles::differs(profile, dump, |control| self.known_value(control))
            }
            _ => false,
        }
    }

    pub(super) fn profile_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Profile");

            let connected = self.dump.is_some();
            let modified = self.profile_modified();
            let active = self.active.as_ref().map(|profile| profile.name.clone());
            let shown = active.clone().unwrap_or_else(|| "None".into());

            let mut chosen = None;
            ui.add_enabled_ui(connected, |ui| {
                egui::ComboBox::from_id_salt("profile")
                    .width(170.0)
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        if self.profiles.is_empty() {
                            ui.weak("No saved profiles");
                        }
                        for name in &self.profiles {
                            if ui.selectable_label(active.as_ref() == Some(name), name).clicked() {
                                chosen = Some(name.clone());
                            }
                        }
                    });
            });
            if modified {
                let size = egui::vec2(8.0, ui.spacing().interact_size.y);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, theme::ACCENT);
                response.on_hover_text("Unsaved changes");
            }
            if let Some(name) = chosen {
                // Choosing the profile in use again is a way to go back to it.
                if modified && active.as_ref() != Some(&name) {
                    self.switch_dialog = Some(name);
                } else {
                    self.apply_profile(&name);
                }
            }

            let button = if connected && modified {
                widgets::primary_button("Save")
            } else {
                egui::Button::new("Save")
            };
            let save = ui.add_enabled(connected && modified, button);
            if save
                .on_hover_text(format!(
                    "Store the current settings in this profile ({})",
                    ui.ctx().format_shortcut(&SAVE)
                ))
                .clicked()
            {
                if let Some(name) = &active {
                    if let Err(error) = self.save_profile(name) {
                        self.fail(error);
                    }
                }
            }

            ui.menu_button("More", |ui| {
                if ui.add_enabled(connected, egui::Button::new("Save as…")).clicked() {
                    self.name_dialog = Some(NameDialog::new(None));
                }
                let revert = ui.add_enabled(connected && modified, egui::Button::new("Revert"));
                if revert
                    .on_hover_text("Go back to the profile as it was saved")
                    .clicked()
                {
                    if let Some(name) = &active {
                        self.apply_profile(name);
                    }
                }
                if ui
                    .add_enabled(active.is_some(), egui::Button::new("Rename…"))
                    .clicked()
                {
                    self.name_dialog = Some(NameDialog::new(active.clone()));
                }
                if ui
                    .add_enabled(active.is_some(), egui::Button::new("Delete…"))
                    .clicked()
                {
                    self.delete_dialog.clone_from(&active);
                }
                ui.separator();
                if ui
                    .add_enabled(!self.profiles.is_empty(), egui::Button::new("Manage profiles…"))
                    .clicked()
                {
                    self.manage_dialog = true;
                }
                ui.separator();
                let reset = ui.add_enabled(connected, egui::Button::new("Reset all controls…"));
                if reset.on_hover_text("Restore the factory values").clicked() {
                    self.confirm = Confirm::ResetAll;
                }
            });
        });
    }

    pub(super) fn profile_dialogs(&mut self, ui: &mut Ui) {
        // The list comes first so the dialogs it opens are drawn above it.
        self.manage_dialog(ui);
        self.switch_dialog(ui);
        self.name_dialog(ui);
        self.delete_dialog(ui);
        self.settings_dialog(ui);
    }

    /// Asks what to do with unsaved changes before another profile replaces them.
    pub(super) fn switch_dialog(&mut self, ui: &mut Ui) {
        let Some(target) = self.switch_dialog.clone() else {
            return;
        };
        let Some(current) = self.active.as_ref().map(|profile| profile.name.clone()) else {
            self.switch_dialog = None;
            self.apply_profile(&target);
            return;
        };

        #[derive(Clone, Copy)]
        enum Answer {
            Save,
            Discard,
            Cancel,
        }

        let modal = egui::Modal::new(egui::Id::unique("profile-switch")).show(ui.ctx(), |ui| {
            ui.set_width(theme::WIDE_DIALOG_WIDTH);
            ui.label(
                RichText::new(format!("Save the changes to “{current}”?"))
                    .strong()
                    .size(theme::TITLE_SIZE),
            );
            ui.label(format!(
                "The settings no longer match the profile. Switching to “{target}” replaces them."
            ));
            ui.add_space(theme::DIALOG_GAP);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = widgets::primary_button("Save and switch");
                if ui.add(save).clicked() {
                    Some(Answer::Save)
                } else if ui.button("Discard").clicked() {
                    Some(Answer::Discard)
                } else if ui.button("Cancel").clicked() {
                    Some(Answer::Cancel)
                } else {
                    None
                }
            })
            .inner
        });

        let answer = modal
            .inner
            .or_else(|| modal.should_close().then_some(Answer::Cancel));
        match answer {
            None => return,
            Some(Answer::Cancel) => {}
            Some(Answer::Discard) => self.apply_profile(&target),
            Some(Answer::Save) => match self.save_profile(&current) {
                Ok(()) => self.apply_profile(&target),
                Err(error) => self.fail(error),
            },
        }
        self.switch_dialog = None;
    }

    /// Lists every profile, to rename or delete one that is not in use.
    pub(super) fn manage_dialog(&mut self, ui: &mut Ui) {
        if !self.manage_dialog {
            return;
        }
        let active = self.active.as_ref().map(|profile| profile.name.as_str());
        let mut rename = None;
        let mut delete = None;

        let modal = egui::Modal::new(egui::Id::unique("profile-manage")).show(ui.ctx(), |ui| {
            ui.set_width(theme::WIDE_DIALOG_WIDTH);
            ui.label(RichText::new("Profiles").strong().size(theme::TITLE_SIZE));
            ui.add_space(4.0);

            if self.profiles.is_empty() {
                ui.weak("No saved profiles");
            }
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for name in &self.profiles {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Delete…").clicked() {
                                delete = Some(name.clone());
                            }
                            if ui.button("Rename…").clicked() {
                                rename = Some(name.clone());
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                if active == Some(name.as_str()) {
                                    ui.add(egui::Label::new(RichText::new(name).strong()).truncate())
                                        .on_hover_text("The profile in use");
                                } else {
                                    ui.add(egui::Label::new(name).truncate());
                                }
                            });
                        });
                    });
                }
            });

            ui.add_space(theme::DIALOG_GAP);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.button("Close").clicked()
            })
            .inner
        });

        if rename.is_some() {
            self.name_dialog = Some(NameDialog::new(rename));
        }
        if delete.is_some() {
            self.delete_dialog = delete;
        }
        // While a dialog is open above the list, closing applies to that one.
        let covered = self.name_dialog.is_some() || self.delete_dialog.is_some();
        if modal.inner || (modal.should_close() && !covered) {
            self.manage_dialog = false;
        }
    }

    pub(super) fn name_dialog(&mut self, ui: &mut Ui) {
        let Some(mut dialog) = self.name_dialog.take() else {
            return;
        };
        let (title, action) = match &dialog.target {
            Some(old) => (format!("Rename “{old}”"), "Rename"),
            None => ("Save as a new profile".to_owned(), "Save"),
        };

        let modal = egui::Modal::new(egui::Id::unique("profile-name")).show(ui.ctx(), |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.label(RichText::new(title).strong().size(theme::TITLE_SIZE));
            let field = ui.add(
                egui::TextEdit::singleline(&mut dialog.text)
                    .hint_text("Profile name")
                    .desired_width(f32::INFINITY),
            );
            if !dialog.opened {
                dialog.opened = true;
                field.request_focus();
            }
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if let Some(error) = &dialog.error {
                ui.label(RichText::new(error).color(theme::ERROR).small());
            }
            ui.add_space(theme::DIALOG_GAP);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirmed = ui.add(widgets::primary_button(action)).clicked();
                let cancelled = ui.button("Cancel").clicked();
                (confirmed || entered, cancelled)
            })
            .inner
        });

        let (confirmed, cancelled) = modal.inner;
        if cancelled || modal.should_close() {
            return;
        }
        if confirmed {
            let name = dialog.text.trim().to_owned();
            let current = self.active.as_ref().map(|profile| profile.name.clone());
            let result = match (profiles::check_name(&name), &dialog.target) {
                (Err(error), _) => Err(error.to_owned()),
                (Ok(()), Some(old)) if *old == name => Ok(()),
                (Ok(()), Some(old)) => profiles::rename(&self.profile_directory, old, &name).map(|()| {
                    self.profiles = profiles::list(&self.profile_directory);
                    if let Some(profile) = self.active.as_mut().filter(|profile| profile.name == *old) {
                        profile.name.clone_from(&name);
                    }
                    self.notice(format!("Profile “{old}” renamed to “{name}”"));
                }),
                (Ok(()), None) if self.profiles.contains(&name) && current.as_ref() != Some(&name) => {
                    Err(format!("A profile named “{name}” already exists"))
                }
                (Ok(()), None) => self.save_profile(&name),
            };
            match result {
                Ok(()) => return,
                Err(error) => dialog.error = Some(error),
            }
        }
        self.name_dialog = Some(dialog);
    }

    pub(super) fn delete_dialog(&mut self, ui: &mut Ui) {
        let Some(name) = self.delete_dialog.clone() else {
            return;
        };
        let in_use = self.active.as_ref().is_some_and(|profile| profile.name == name);

        let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "profile-delete",
            &format!("Delete profile “{name}”?"),
            "The camera keeps its current settings.",
            widgets::danger_button("Delete"),
        ) else {
            return;
        };
        if confirmed {
            match profiles::delete(&self.profile_directory, &name) {
                Ok(()) => {
                    if in_use {
                        self.active = None;
                    }
                    self.notice(format!("Profile “{name}” deleted"));
                }
                Err(error) => self.fail(error),
            }
            self.profiles = profiles::list(&self.profile_directory);
        }
        self.delete_dialog = None;
    }
}
