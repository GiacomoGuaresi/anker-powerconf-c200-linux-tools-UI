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

    /// Saves into the profile in use, or asks for a name when there is none.
    pub(super) fn save_active(&mut self) {
        match self.active.as_ref().map(|profile| profile.name.clone()) {
            Some(name) => {
                if self.profile_modified() {
                    if let Err(error) = self.save_profile(&name) {
                        self.fail(error);
                    }
                }
            }
            None => self.name_dialog = Some(NameDialog::new(None)),
        }
    }

    /// Applies a profile, asking first when that would lose unsaved changes.
    fn choose_profile(&mut self, name: &str) {
        let in_use = self.active.as_ref().is_some_and(|profile| profile.name == name);
        // Choosing the profile in use again is a way to go back to it.
        if self.profile_modified() && !in_use {
            self.switch_dialog = Some(name.to_owned());
        } else {
            self.apply_profile(name);
        }
    }

    /// The profile in use, in the header of the panel.
    pub(super) fn profile_row(&mut self, ui: &mut Ui) {
        let connected = self.dump.is_some();
        let modified = self.profile_modified();
        let active = self.active.as_ref().map(|profile| profile.name.clone());

        ui.horizontal(|ui| {
            // From the right, so the list takes the room the rest leaves.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = if connected && modified {
                    widgets::primary_button("Save")
                } else {
                    egui::Button::new("Save")
                };
                let shortcut = ui.ctx().format_shortcut(&SAVE);
                let hint = match &active {
                    Some(name) => format!("Store the current settings in “{name}” ({shortcut})"),
                    None => format!("Store the current settings as a new profile ({shortcut})"),
                };
                let enabled = connected && (modified || active.is_none());
                if ui.add_enabled(enabled, button).on_hover_text(hint).clicked() {
                    self.save_active();
                }

                if modified {
                    let size = egui::vec2(8.0, ui.spacing().interact_size.y);
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.5, theme::ACCENT);
                    response.on_hover_text("Unsaved changes");
                }

                let mut chosen = None;
                let shown = active.clone().unwrap_or_else(|| "No profile".into());
                ui.add_enabled_ui(connected, |ui| {
                    egui::ComboBox::from_id_salt("profile")
                        .width(ui.available_width())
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
                if let Some(name) = chosen {
                    self.choose_profile(&name);
                }
            });
        });
    }

    pub(super) fn profile_dialogs(&mut self, ui: &mut Ui) {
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

    /// The page of the saved profiles: apply, rename or delete any of them.
    pub(super) fn profiles_page(&mut self, ui: &mut Ui) {
        enum Action {
            Apply,
            Rename,
            Delete,
        }

        let connected = self.dump.is_some();
        let modified = self.profile_modified();
        let active = self.active.as_ref().map(|profile| profile.name.as_str());
        let mut wanted = None;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Profiles").strong().size(theme::TITLE_SIZE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let new = ui.add_enabled(connected, egui::Button::new("New…"));
                if new
                    .on_hover_text("Store the current settings as a new profile")
                    .clicked()
                {
                    self.name_dialog = Some(NameDialog::new(None));
                }
            });
        });

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.profiles.is_empty() {
                ui.weak("No saved profiles. “New…” stores the current settings under a name.");
            }
            for name in &self.profiles {
                let in_use = active == Some(name.as_str());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let delete = ui.add(widgets::icon_button(icons::DELETE));
                        if delete.on_hover_text("Delete…").clicked() {
                            wanted = Some((Action::Delete, name.clone()));
                        }
                        let rename = ui.add(widgets::icon_button(icons::RENAME));
                        if rename.on_hover_text("Rename…").clicked() {
                            wanted = Some((Action::Rename, name.clone()));
                        }

                        let (label, hint, enabled) = if in_use {
                            (
                                "Revert",
                                "Go back to the profile as it was saved",
                                connected && modified,
                            )
                        } else {
                            ("Apply", "Set the camera as this profile says", connected)
                        };
                        let apply = ui.add_enabled(enabled, egui::Button::new(label));
                        if apply.on_hover_text(hint).clicked() {
                            wanted = Some((Action::Apply, name.clone()));
                        }

                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            if in_use {
                                ui.add(egui::Label::new(RichText::new(name).strong()).truncate())
                                    .on_hover_text("The profile in use");
                            } else {
                                ui.add(egui::Label::new(name).truncate());
                            }
                        });
                    });
                });
            }

            ui.separator();
            let reset = ui.add_enabled(connected, egui::Button::new("Reset all controls…"));
            if reset
                .on_hover_text("Restore the factory values on every page")
                .clicked()
            {
                self.confirm = Confirm::ResetAll;
            }
        });

        match wanted {
            Some((Action::Apply, name)) => self.choose_profile(&name),
            Some((Action::Rename, name)) => self.name_dialog = Some(NameDialog::new(Some(name))),
            Some((Action::Delete, name)) => self.delete_dialog = Some(name),
            None => {}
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
