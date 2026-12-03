//! The rows of the camera controls.

use super::*;

impl App {
    pub(super) fn reset_all(&mut self, dump: &Dump) {
        // Automatic modes go first: their manual counterparts are skipped
        // because the camera refuses them while the automatic mode is on.
        let resettable = |control: &&Control| {
            control.available
                && control.default.is_some()
                && control.name != "auto_exposure"
                && !layout::is_manual_only(&control.name)
        };
        let (switches, others): (Vec<_>, Vec<_>) = dump
            .controls
            .iter()
            .filter(resettable)
            .partition(|control| control.kind == ControlType::Bool);

        for control in switches.into_iter().chain(others) {
            if let Some(default) = control.default {
                if self.shown_value(control) != default {
                    self.set(control, default);
                }
            }
        }
    }

    /// What a closed section says about its settings.
    pub(super) fn summary(&self, section: &layout::Section, dump: &Dump) -> String {
        let control = |name: &str| dump.control(name).filter(|control| control.available);
        let value = |name: &str| control(name).map(|control| self.shown_value(control));
        let text =
            |name: &str| control(name).map(|control| layout::describe(control, self.shown_value(control)));
        let automatic_or = |automatic: bool, manual: Option<String>| {
            if automatic {
                "Auto".to_owned()
            } else {
                manual.unwrap_or_else(|| "Manual".to_owned())
            }
        };

        match section.title {
            "Framing" => [text("fov"), text("zoom_absolute")]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
            "Exposure" => automatic_or(
                value("auto_exposure") != Some(MANUAL_EXPOSURE),
                text("exposure_time_absolute"),
            ),
            "White balance" => automatic_or(
                value("white_balance_automatic") != Some(0),
                text("white_balance_temperature"),
            ),
            "Focus" => automatic_or(value("focus_automatic_continuous") != Some(0), None),
            "Flicker" => text("power_line_frequency").unwrap_or_default(),
            _ => {
                let changed = section
                    .controls
                    .iter()
                    .filter_map(|name| control(name))
                    .filter(|control| {
                        control
                            .default
                            .is_some_and(|default| self.shown_value(control) != default)
                    })
                    .count();
                match changed {
                    0 => "Default".to_owned(),
                    count => format!("{count} changed"),
                }
            }
        }
    }

    pub(super) fn sections(&mut self, ui: &mut Ui, dump: &Dump) {
        let available = |name: &str| dump.control(name).is_some_and(|control| control.available);

        for section in layout::SECTIONS {
            let shown = section.controls.iter().any(|&name| match name {
                "pan_tilt" => available("pan_absolute") && available("tilt_absolute"),
                name => available(name),
            });
            if !shown {
                continue;
            }

            // The header is drawn here, not by egui, so it can show the summary
            // and so a click on the title opens and closes the section.
            let id = ui.make_persistent_id(section.title);
            let mut state =
                egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
            let header = ui.horizontal(|ui| {
                state.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
                let title = egui::Label::new(RichText::new(section.title).strong())
                    .selectable(false)
                    .sense(egui::Sense::click());
                let clicked = ui.add(title).clicked();
                if !state.is_open() {
                    ui.weak(self.summary(section, dump));
                }
                clicked
            });
            if header.inner {
                state.toggle(ui);
            }
            state.show_body_indented(&header.response, ui, |ui| {
                for &name in section.controls {
                    if name == "pan_tilt" {
                        self.pan_tilt_row(ui, dump);
                    } else if let Some(control) = dump.control(name).filter(|control| control.available) {
                        self.control_row(ui, control);
                    }
                }
                ui.add_space(4.0);
            });
        }
    }

    pub(super) fn control_row(&mut self, ui: &mut Ui, control: &Control) {
        let enabled = !control.inactive;
        let row = ui.horizontal(|ui| {
            row_label(ui, &control.name);
            ui.add_enabled_ui(enabled, |ui| {
                // The widgets share one width so the reset buttons form a column.
                let size = egui::vec2(theme::CONTROL_WIDTH, ui.spacing().interact_size.y);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(theme::CONTROL_WIDTH);
                    match control.name.as_str() {
                        "auto_exposure" => self.manual_exposure(ui, control),
                        "anti_flicker" => self.anti_flicker(ui, control),
                        _ => match control.kind {
                            ControlType::Bool => self.switch(ui, control),
                            ControlType::Int => self.slider(ui, control),
                            ControlType::Choice => self.choice(ui, control),
                        },
                    }
                });
                self.reset_button(ui, control);
            });
        });

        if !enabled {
            row.response.on_hover_text(layout::inactive_hint(&control.name));
        } else if layout::needs_streaming(&control.name) && !self.preview_on {
            // With the video on the camera is in use, and the control just works.
            ui.horizontal(|ui| {
                ui.add_space(theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
                ui.label(RichText::new("Works while the camera is in use.").weak().small());
                if ui.link(RichText::new("Turn on preview").small()).clicked() {
                    self.toggle_preview(ui.ctx());
                }
            });
        }
    }

    /// Puts a control back to its factory value, where the camera tells it.
    pub(super) fn reset_button(&mut self, ui: &mut Ui, control: &Control) {
        // Automatic exposure is the default, and the one value that cannot be written.
        let Some(default) = control.default.filter(|_| control.name != "auto_exposure") else {
            return;
        };
        let current = self.shown_value(control);
        let reset = ui.add_enabled(current != default, egui::Button::new("↩").frame(false));
        let hint = format!("Reset to {}", layout::describe(control, default));
        if reset.on_hover_text(hint).clicked() {
            self.set(control, default);
        }
    }

    pub(super) fn anti_flicker(&mut self, ui: &mut Ui, control: &Control) {
        const FREQUENCIES: [i32; 2] = [50, 60];
        let current = self.shown_value(control);
        let selected = FREQUENCIES.iter().position(|&frequency| frequency == current);

        let labels = FREQUENCIES.map(|frequency| format!("{frequency} Hz"));
        if let Some(index) = widgets::segmented(ui, &labels, selected) {
            if selected != Some(index) {
                self.set(control, FREQUENCIES[index]);
            }
        }
        if selected.is_none() {
            ui.weak("not set here yet")
                .on_hover_text("The camera cannot tell which one it uses. Choose one to set it.");
        }
    }

    pub(super) fn switch(&mut self, ui: &mut Ui, control: &Control) {
        let mut on = self.shown_value(control) != 0;
        if widgets::toggle(ui, &mut on).changed() {
            self.set(control, i32::from(on));
        }
    }

    pub(super) fn slider(&mut self, ui: &mut Ui, control: &Control) {
        let (Some(min), Some(max)) = (control.min, control.max) else {
            return;
        };
        let step = control.step.unwrap_or(1).max(1);
        let current = self.shown_value(control);
        let mut value = current;

        ui.add(
            egui::Slider::new(&mut value, min..=max)
                .step_by(f64::from(step))
                .show_value(false),
        );
        ui.add(
            egui::DragValue::new(&mut value)
                .range(min..=max)
                .speed(f64::from(step))
                .custom_formatter(|number, _| layout::format_value(&control.name, number.round() as i32))
                .custom_parser(|text| layout::parse_value(&control.name, text)),
        );

        if value != current {
            self.set(control, value);
        }
    }

    /// A few choices sit side by side; a long list goes in a menu.
    pub(super) fn choice(&mut self, ui: &mut Ui, control: &Control) {
        if control.choices.len() > 4 {
            self.combo(ui, control);
            return;
        }
        let current = self.shown_value(control);
        let selected = control.choices.iter().position(|choice| choice.value == current);
        let labels: Vec<String> = control
            .choices
            .iter()
            .map(|choice| layout::choice_label(&control.name, choice))
            .collect();

        if let Some(index) = widgets::segmented(ui, &labels, selected) {
            if selected != Some(index) {
                self.set(control, control.choices[index].value);
            }
        }
    }

    pub(super) fn combo(&mut self, ui: &mut Ui, control: &Control) {
        let current = self.shown_value(control);
        egui::ComboBox::from_id_salt(&control.name)
            .selected_text(layout::describe(control, current))
            .show_ui(ui, |ui| {
                for choice in &control.choices {
                    let label = layout::choice_label(&control.name, choice);
                    if ui.selectable_label(choice.value == current, label).clicked()
                        && choice.value != current
                    {
                        self.set(control, choice.value);
                    }
                }
            });
    }

    /// The C200 can be switched to manual exposure but not back: only
    /// reconnecting it restores automatic exposure.
    pub(super) fn manual_exposure(&mut self, ui: &mut Ui, control: &Control) {
        let manual = self.shown_value(control) == MANUAL_EXPOSURE;
        let mut on = manual;

        ui.add_enabled_ui(!manual, |ui| {
            if widgets::toggle(ui, &mut on).changed() && on {
                self.confirm = Confirm::ManualExposure;
            }
        });
        if manual {
            ui.weak("Reconnect the camera for automatic");
        }
    }

    pub(super) fn pan_tilt_row(&mut self, ui: &mut Ui, dump: &Dump) {
        let available = |name| dump.control(name).filter(|control: &&Control| control.available);
        let (Some(pan), Some(tilt)) = (available("pan_absolute"), available("tilt_absolute")) else {
            return;
        };
        let axis = |control: &Control, value| {
            Some(Axis {
                value,
                min: control.min?,
                max: control.max?,
                step: control.step.unwrap_or(1),
            })
        };
        let (Some(pan_axis), Some(tilt_axis)) = (
            axis(pan, self.shown_value(pan)),
            axis(tilt, self.shown_value(tilt)),
        ) else {
            return;
        };

        // Pan and tilt move a crop of the sensor, so there is nothing to move
        // until the picture is zoomed in.
        let zoomed = dump
            .control("zoom_absolute")
            .is_none_or(|zoom| zoom.min.is_none_or(|min| self.shown_value(zoom) > min));

        let row = ui.horizontal(|ui| {
            row_label(ui, "pan_tilt");
            ui.add_enabled_ui(zoomed, |ui| {
                ui.vertical(|ui| {
                    if let Some((new_pan, new_tilt)) = widgets::pan_tilt_pad(ui, pan_axis, tilt_axis) {
                        if new_pan != pan_axis.value {
                            self.set(pan, new_pan);
                        }
                        if new_tilt != tilt_axis.value {
                            self.set(tilt, new_tilt);
                        }
                    }

                    let centred = pan_axis.value == 0 && tilt_axis.value == 0;
                    if ui.add_enabled(!centred, egui::Button::new("Center")).clicked() {
                        self.set(pan, 0);
                        self.set(tilt, 0);
                    }
                });
            });
        });

        if !zoomed {
            row.response.on_hover_text("Zoom in to move the picture");
        }
    }

    pub(super) fn dialogs(&mut self, ui: &mut Ui, dump: &Dump) {
        let (title, body, action) = match self.confirm {
            Confirm::None => return,
            Confirm::ManualExposure => (
                "Switch to manual exposure?",
                "The camera cannot be switched back to automatic exposure from here. \
                 To return to automatic you will have to unplug it and plug it in again.",
                "Use manual exposure",
            ),
            Confirm::ResetAll => (
                "Reset all controls?",
                "Picture, focus, white balance and zoom return to their factory values. \
                 Field of view and exposure mode are not changed.",
                "Reset all",
            ),
        };

        let Some(confirmed) =
            widgets::confirm(ui.ctx(), "confirm", title, body, widgets::primary_button(action))
        else {
            return;
        };
        if confirmed {
            match self.confirm {
                Confirm::ManualExposure => {
                    if let Some(control) = dump.control("auto_exposure") {
                        self.set(control, MANUAL_EXPOSURE);
                    }
                }
                Confirm::ResetAll => self.reset_all(dump),
                Confirm::None => {}
            }
        }
        self.confirm = Confirm::None;
    }
}

fn row_label(ui: &mut Ui, name: &str) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(theme::LABEL_WIDTH, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(theme::LABEL_WIDTH);
            ui.label(layout::label(name));
        },
    );
}
