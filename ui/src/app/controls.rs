//! A page of camera controls and its rows.

use super::*;

/// Whether a reset may write the factory value of a control.
fn resettable(control: &Control) -> bool {
    // Automatic exposure cannot be written, and the manual values are refused
    // while their automatic mode, the factory default, is on.
    control.available
        && control.default.is_some()
        && control.name != "auto_exposure"
        && !layout::is_manual_only(&control.name)
}

impl App {
    /// Puts the controls back to their factory values: those of one page, or all.
    pub(super) fn reset(&mut self, dump: &Dump, page: Option<&layout::Page>) {
        // Automatic modes go first, so what depends on them follows.
        let (switches, others): (Vec<_>, Vec<_>) = dump
            .controls
            .iter()
            .filter(|control| resettable(control))
            .filter(|control| page.is_none_or(|page| page.holds(&control.name)))
            .partition(|control| control.kind == ControlType::Bool);

        for control in switches.into_iter().chain(others) {
            if let Some(default) = control.default {
                if self.shown_value(control) != default {
                    self.set(control, default);
                }
            }
        }
    }

    /// Whether a reset of the page would change anything.
    fn page_changed(&self, dump: &Dump, page: &layout::Page) -> bool {
        dump.controls
            .iter()
            .filter(|control| resettable(control) && page.holds(&control.name))
            .any(|control| control.default != Some(self.shown_value(control)))
    }

    pub(super) fn page(&mut self, ui: &mut Ui, dump: &Dump, page: &layout::Page) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(page.title).strong().size(theme::TITLE_SIZE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let reset = ui.add_enabled(self.page_changed(dump, page), egui::Button::new("Reset"));
                if reset
                    .on_hover_text("Put the controls of this page back to their factory values")
                    .clicked()
                {
                    self.reset(dump, Some(page));
                }
            });
        });

        let available = |name: &str| dump.control(name).is_some_and(|control| control.available);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for group in page.groups {
                let shown = group.controls.iter().any(|&name| match name {
                    "pan_tilt" => available("pan_absolute") && available("tilt_absolute"),
                    name => available(name),
                });
                if !shown {
                    continue;
                }

                if let Some(title) = group.title {
                    ui.add_space(2.0);
                    ui.label(RichText::new(title).weak().small());
                }
                widgets::card(ui, |ui| {
                    for &name in group.controls {
                        if name == "pan_tilt" {
                            self.pan_tilt_row(ui, dump);
                        } else if let Some(control) = dump.control(name).filter(|control| control.available) {
                            self.control_row(ui, control);
                        }
                    }
                });
            }
        });
    }

    fn control_row(&mut self, ui: &mut Ui, control: &Control) {
        let enabled = !control.inactive;
        let row = ui.add_enabled_ui(enabled, |ui| match (control.name.as_str(), control.kind) {
            ("auto_exposure", _) => self.manual_exposure(ui, control),
            ("anti_flicker", _) => self.anti_flicker(ui, control),
            (_, ControlType::Bool) => self.switch(ui, control),
            (_, ControlType::Int) => self.slider(ui, control),
            (_, ControlType::Choice) => self.choice(ui, control),
        });

        if !enabled {
            row.response.on_hover_text(layout::inactive_hint(&control.name));
        } else if layout::needs_streaming(&control.name) && !self.preview_on {
            // With the video on the camera is in use, and the control just works.
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Works while the camera is in use.").weak().small());
                if ui.link(RichText::new("Turn on the camera").small()).clicked() {
                    self.toggle_preview(ui.ctx());
                }
            });
        }
    }

    fn anti_flicker(&mut self, ui: &mut Ui, control: &Control) {
        const FREQUENCIES: [i32; 2] = [50, 60];
        let current = self.shown_value(control);
        let selected = FREQUENCIES.iter().position(|&frequency| frequency == current);

        ui.label(layout::label(&control.name));
        let labels = FREQUENCIES.map(|frequency| format!("{frequency} Hz"));
        if let Some(index) = widgets::segmented(ui, &labels, selected) {
            if selected != Some(index) {
                self.set(control, FREQUENCIES[index]);
            }
        }
        if selected.is_none() {
            ui.label(RichText::new("Not set here yet.").weak().small())
                .on_hover_text("The camera cannot tell which one it uses. Choose one to set it.");
        }
    }

    /// The name on the left and the switch against the right edge.
    fn switch_row(ui: &mut Ui, name: &str, on: &mut bool) -> egui::Response {
        ui.horizontal(|ui| {
            ui.label(layout::label(name));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| widgets::toggle(ui, on))
                .inner
        })
        .inner
    }

    fn switch(&mut self, ui: &mut Ui, control: &Control) {
        let mut on = self.shown_value(control) != 0;
        if Self::switch_row(ui, &control.name, &mut on).changed() {
            self.set(control, i32::from(on));
        }
    }

    /// The name and the value on one line; below, the slider between a
    /// button to lower it and one to raise it.
    fn slider(&mut self, ui: &mut Ui, control: &Control) {
        let (Some(min), Some(max)) = (control.min, control.max) else {
            return;
        };
        let step = control.step.unwrap_or(1).max(1);
        let nudge = layout::nudge(&control.name, step);
        let label = layout::label(&control.name);
        let current = self.shown_value(control);
        let mut value = current;

        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    egui::DragValue::new(&mut value)
                        .range(min..=max)
                        .speed(f64::from(step))
                        .custom_formatter(|number, _| {
                            layout::format_value(&control.name, number.round() as i32)
                        })
                        .custom_parser(|text| layout::parse_value(&control.name, text)),
                );
            });
        });
        ui.horizontal(|ui| {
            // So the two buttons are as small as their icons allow.
            ui.spacing_mut().button_padding = egui::vec2(2.0, 2.0);
            let less = ui.add_enabled(current > min, widgets::icon_button(icons::LESS));
            if less.on_hover_text(format!("Lower {label}")).clicked() {
                value = (current - nudge).max(min);
            }

            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().slider_width = ui.available_width() - widgets::ICON_BUTTON - gap;
            let slider = ui.add(
                egui::Slider::new(&mut value, min..=max)
                    .step_by(f64::from(step))
                    .show_value(false),
            );
            if let Some(default) = control.default {
                // The second click of the two lands on the slider as well.
                if slider.double_clicked() {
                    value = default;
                }
                let default = layout::describe(control, default);
                slider.on_hover_text(format!("Double-click for the factory value, {default}"));
            }

            let more = ui.add_enabled(current < max, widgets::icon_button(icons::MORE));
            if more.on_hover_text(format!("Raise {label}")).clicked() {
                value = (current + nudge).min(max);
            }
        });

        if value != current {
            self.set(control, value);
        }
    }

    /// A few choices sit side by side; a long list goes in a menu.
    fn choice(&mut self, ui: &mut Ui, control: &Control) {
        ui.label(layout::label(&control.name));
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

    fn combo(&mut self, ui: &mut Ui, control: &Control) {
        let current = self.shown_value(control);
        egui::ComboBox::from_id_salt(&control.name)
            .width(ui.available_width())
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
    fn manual_exposure(&mut self, ui: &mut Ui, control: &Control) {
        let manual = self.shown_value(control) == MANUAL_EXPOSURE;
        let mut on = manual;

        ui.add_enabled_ui(!manual, |ui| {
            if Self::switch_row(ui, &control.name, &mut on).changed() && on {
                self.confirm = Confirm::ManualExposure;
            }
        });
        if manual {
            ui.label(
                RichText::new("Reconnect the camera to go back to automatic.")
                    .weak()
                    .small(),
            );
        }
    }

    fn pan_tilt_row(&mut self, ui: &mut Ui, dump: &Dump) {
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

        let row = ui.add_enabled_ui(zoomed, |ui| {
            ui.horizontal(|ui| {
                ui.label(layout::label("pan_tilt"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let centred = pan_axis.value == 0 && tilt_axis.value == 0;
                    if ui.add_enabled(!centred, egui::Button::new("Center")).clicked() {
                        self.set(pan, 0);
                        self.set(tilt, 0);
                    }
                });
            });
            ui.vertical_centered(|ui| {
                if let Some((new_pan, new_tilt)) = widgets::pan_tilt_pad(ui, pan_axis, tilt_axis) {
                    if new_pan != pan_axis.value {
                        self.set(pan, new_pan);
                    }
                    if new_tilt != tilt_axis.value {
                        self.set(tilt, new_tilt);
                    }
                }
            });
        });

        if !zoomed {
            row.response.on_hover_text("Zoom in to move the picture");
        }
    }

    /// The questions asked before something that is not easily undone.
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
                Confirm::ResetAll => self.reset(dump, None),
                Confirm::None => {}
            }
        }
        self.confirm = Confirm::None;
    }
}
