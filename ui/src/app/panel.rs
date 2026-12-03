//! The rail that chooses the page and the panel beside it: the camera, the
//! profile in use and the page in view.

use super::*;

/// What the panel shows under its header.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum View {
    /// A page of camera controls, by its place in `layout::PAGES`.
    Controls(usize),
    Profiles,
}

impl View {
    /// The pages of the rail, from the top.
    pub(super) const COUNT: usize = layout::PAGES.len() + 1;

    pub(super) fn at(index: usize) -> Self {
        if index < layout::PAGES.len() {
            Self::Controls(index)
        } else {
            Self::Profiles
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Controls(index) => index,
            Self::Profiles => layout::PAGES.len(),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Controls(index) => layout::PAGES[index].title,
            Self::Profiles => "Profiles",
        }
    }

    fn icon(self) -> char {
        match self {
            Self::Controls(index) => layout::PAGES[index].icon,
            Self::Profiles => icons::PROFILES,
        }
    }

    /// The page called `title`, whatever the case of its letters.
    pub(super) fn named(title: &str) -> Option<Self> {
        (0..Self::COUNT)
            .map(Self::at)
            .find(|view| view.title().eq_ignore_ascii_case(title))
    }

    fn memory() -> egui::Id {
        egui::Id::unique("view")
    }

    /// The page that was in view when the window was last closed.
    pub(super) fn remembered(ctx: &egui::Context) -> Self {
        let index = ctx.data_mut(|data| data.get_persisted::<usize>(Self::memory()));
        Self::at(index.unwrap_or(0))
    }

    /// The keys that bring this page in view.
    pub(super) fn shortcut(self) -> egui::KeyboardShortcut {
        const KEYS: [egui::Key; View::COUNT] =
            [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4];
        egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, KEYS[self.index()])
    }
}

impl App {
    pub(super) fn show_view(&mut self, ctx: &egui::Context, view: View) {
        self.view = view;
        ctx.data_mut(|data| data.insert_persisted(View::memory(), view.index()));
    }

    /// The strip of icons along the left edge.
    pub(super) fn rail(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.vertical_centered(|ui| {
            for view in (0..View::COUNT).map(View::at) {
                let button = widgets::rail_button(ui, view.icon(), view.title(), self.view == view);
                let hint = format!(
                    "{} ({})",
                    view.title(),
                    ui.ctx().format_shortcut(&view.shortcut())
                );
                if button.on_hover_text(hint).clicked() {
                    self.show_view(ui.ctx(), view);
                }
            }

            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                let hint = format!("Settings ({})", ui.ctx().format_shortcut(&SETTINGS));
                let settings = widgets::rail_button(ui, icons::SETTINGS, "Settings", false);
                if settings.on_hover_text(hint).clicked() {
                    self.open_settings();
                }

                let (icon, name, hint) = if self.geometry.compact {
                    (
                        icons::SHOW_VIDEO,
                        "Show the video",
                        "Make room for the video beside the controls",
                    )
                } else {
                    (
                        icons::HIDE_VIDEO,
                        "Hide the video",
                        "Leave only the controls, in a small window. Turns the camera off",
                    )
                };
                let compact = widgets::rail_button(ui, icon, name, false);
                if compact.on_hover_text(hint).clicked() {
                    self.set_compact(ui.ctx(), !self.geometry.compact);
                }
            });
        });
    }

    /// The panel: what does not change with the page, then the page.
    pub(super) fn side(&mut self, ui: &mut Ui, dump: Option<&Dump>) {
        self.header(ui);
        ui.separator();

        match (self.view, dump) {
            (View::Profiles, _) => self.profiles_page(ui),
            (View::Controls(_), None) => self.no_camera(ui),
            (View::Controls(index), Some(dump)) => self.page(ui, dump, &layout::PAGES[index]),
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        if self.devices.len() > 1 {
            self.device_choice(ui);
        } else {
            let name = self
                .devices
                .first()
                .map_or("Anker PowerConf C200", Device::short_name);
            ui.add(egui::Label::new(RichText::new(name).strong().size(theme::TITLE_SIZE)).truncate());
        }
        self.status_line(ui);
        self.profile_row(ui);
    }

    /// Chooses among the cameras, when there is more than one.
    fn device_choice(&mut self, ui: &mut Ui) {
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
            .width(ui.available_width())
            .selected_text(RichText::new(selected).strong())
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

    /// The state of the connection with the camera.
    fn status_line(&self, ui: &mut Ui) {
        let quiet = ui.visuals().weak_text_color();
        let (dot, colour, text) = match (&self.problem, &self.dump) {
            (Some(problem), _) => {
                let text = match problem {
                    Problem::PermissionDenied(_) => "No permission to use the camera",
                    Problem::ToolMissing { .. } => "The camera tool cannot be started",
                    Problem::Other(_) => "The camera does not answer",
                };
                (theme::ERROR, theme::ERROR, text.to_owned())
            }
            (None, Some(dump)) => (theme::OK, quiet, format!("Connected · {}", dump.device)),
            (None, None) => (quiet, quiet, "No camera connected".to_owned()),
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 3.5, dot);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Quick writes pass unnoticed; only a camera that takes its time shows.
                if let Some(since) = self.writing_since {
                    match SLOW_WRITE.checked_sub(since.elapsed()) {
                        Some(left) => ui.ctx().request_repaint_after(left),
                        None => {
                            ui.add(egui::Spinner::new().size(10.0))
                                .on_hover_text("Sending the changes to the camera");
                        }
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let label = egui::Label::new(RichText::new(text).color(colour).small()).truncate();
                    let line = ui.add(label);
                    if let Some(problem) = &self.problem {
                        line.on_hover_text(problem.text());
                    }
                });
            });
        });
    }

    /// Shown in place of the controls: what is wrong and how to put it right.
    fn no_camera(&self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.25);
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
