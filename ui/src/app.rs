mod bars;
mod controls;
mod preferences;
mod profile_ui;
mod video;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};

use crate::backend::{Backend, Control, ControlType, Device, Dump, Event, Problem, Request, Write};
use crate::preview::Preview;
use crate::profiles::{self, Profile};
use crate::settings::{self, Settings};
use crate::widgets::{self, Axis};
use crate::window::Geometry;
use crate::{layout, theme};
use profile_ui::NameDialog;

/// How often the settings file is checked for changes made from the tray.
const SETTINGS_CHECK: Duration = Duration::from_secs(1);
/// How long a confirmation stays in the status bar.
const NOTICE_TIME: Duration = Duration::from_secs(4);
/// A write slower than this shows the activity indicator.
const SLOW_WRITE: Duration = Duration::from_millis(400);
/// How long the window is given to take a new size, and to settle on one.
const RESIZE_TIME: Duration = Duration::from_millis(600);

const SAVE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const PREVIEW: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::P);
const SETTINGS: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma);

/// The V4L2 menu value for manual exposure, the only one the C200 accepts.
const MANUAL_EXPOSURE: i32 = 1;

enum Level {
    Info,
    Warning,
    Error,
}

struct Status {
    level: Level,
    text: String,
    /// When the text gives way to the connection state again.
    expires: Option<Instant>,
}

#[derive(PartialEq)]
enum Confirm {
    None,
    ManualExposure,
    ResetAll,
}

pub struct App {
    backend: Backend,
    devices: Vec<Device>,
    dump: Option<Dump>,
    /// Values chosen in the window that the camera has not confirmed yet.
    /// They are shown instead of the camera's so a slider does not jump back
    /// while it is being dragged.
    edits: HashMap<String, i32>,
    /// The last value written to controls the camera cannot report back.
    remembered: HashMap<String, i32>,
    /// Since when a write has been waiting for the camera.
    writing_since: Option<Instant>,
    /// What keeps the camera out of reach, shown in place of the controls.
    problem: Option<Problem>,
    status: Status,
    confirm: Confirm,
    profile_directory: PathBuf,
    profiles: Vec<String>,
    /// The profile last applied or saved; the settings are compared against it.
    active: Option<Profile>,
    /// A profile to apply as soon as the camera answers.
    apply_on_connect: Option<String>,
    name_dialog: Option<NameDialog>,
    /// The profile whose deletion is being confirmed.
    delete_dialog: Option<String>,
    /// The profile chosen while the one in use has unsaved changes.
    switch_dialog: Option<String>,
    manage_dialog: bool,
    settings: Settings,
    settings_seen: Option<SystemTime>,
    settings_checked: Instant,
    settings_dialog: bool,
    start_at_login: bool,
    /// The answer awaited from the desktop, inside Flatpak.
    login_request: Option<std::sync::mpsc::Receiver<Result<bool, String>>>,
    /// Whether the user wants the video shown.
    preview_on: bool,
    /// The size of the window, with one width for each state of the preview.
    geometry: Geometry,
    geometry_saved: Geometry,
    /// The size being waited on to settle before it is written down.
    geometry_changed: Option<(Geometry, Instant)>,
    /// Until when the size of the window is not to be trusted.
    geometry_hold: Instant,
    remember_geometry: bool,
    /// The running capture; absent while the preview is off or no camera is connected.
    preview: Option<Preview>,
    texture: Option<egui::TextureHandle>,
    /// The video fills the screen, without the controls.
    fullscreen: bool,
    /// The lines of the rule of thirds are drawn over the video.
    grid: bool,
    /// The video is flipped in this window, whatever the camera does.
    mirrored: bool,
    screenshot: Option<Screenshot>,
}

/// Saves a picture of the window and quits; used to check the interface.
struct Screenshot {
    path: PathBuf,
    frames: u32,
    done: Arc<AtomicBool>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        geometry: Geometry,
        profile: Option<String>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);

        let profile_directory = profiles::directory();
        let settings = settings::load();
        cc.egui_ctx.set_theme(theme_preference(settings.theme));
        // The remembered profile is only marked as the one in use; applying
        // happens when it is asked for on the command line.
        let active = settings
            .active_profile
            .as_ref()
            .filter(|_| profile.is_none())
            .and_then(|name| profiles::load(&profile_directory, name).ok());

        let ctx = cc.egui_ctx.clone();
        Self {
            backend: Backend::start(move || ctx.request_repaint()),
            devices: Vec::new(),
            dump: None,
            edits: HashMap::new(),
            remembered: HashMap::new(),
            writing_since: None,
            problem: None,
            status: Status {
                level: Level::Info,
                text: "Looking for the camera…".into(),
                expires: None,
            },
            confirm: Confirm::None,
            profiles: profiles::list(&profile_directory),
            profile_directory,
            active,
            apply_on_connect: profile,
            name_dialog: None,
            delete_dialog: None,
            switch_dialog: None,
            manage_dialog: false,
            settings,
            settings_seen: settings::modified(),
            settings_checked: Instant::now(),
            settings_dialog: false,
            start_at_login: settings::starts_at_login(),
            login_request: None,
            preview_on: geometry.preview,
            geometry,
            geometry_saved: geometry,
            geometry_changed: None,
            geometry_hold: Instant::now() + RESIZE_TIME,
            remember_geometry: screenshot.is_none(),
            preview: None,
            texture: None,
            fullscreen: false,
            grid: false,
            mirrored: false,
            screenshot: screenshot.map(|path| Screenshot {
                path,
                frames: 0,
                done: Arc::default(),
            }),
        }
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.backend.events.try_recv() {
            match event {
                Event::Devices(devices) => self.devices = devices,
                Event::NoCamera => {
                    self.dump = None;
                    self.problem = None;
                    self.edits.clear();
                    self.remembered.clear();
                    self.rest();
                }
                Event::Error(problem) => {
                    // Nothing sent so far can be checked: show what the camera last reported.
                    self.edits.clear();
                    self.fail(problem.text());
                    self.problem = Some(problem);
                }
                Event::WriteFailed { write, error } => self.reject_write(&write, &error),
                Event::State { dump, applied } => self.accept_state(dump, &applied),
            }
        }

        if self.edits.is_empty() {
            self.writing_since = None;
        } else if self.writing_since.is_none() {
            self.writing_since = Some(Instant::now());
        }
    }

    /// The camera refused a value: the control goes back to what it reports.
    fn reject_write(&mut self, write: &Write, error: &str) {
        if self.edits.get(&write.name) == Some(&write.value) {
            self.edits.remove(&write.name);
        }
        let label = layout::label(&write.name);
        if layout::needs_streaming(&write.name) && !self.preview_on {
            self.fail(format!(
                "Could not set {label}: it only changes while the camera is in use. Turn on Preview and try again"
            ));
        } else {
            // The tool names the control and the device before the reason.
            let reason = error.rsplit_once(": ").map_or(error, |(_, reason)| reason);
            self.fail(format!("Could not set {label}: {reason}"));
        }
    }

    fn accept_state(&mut self, dump: Dump, applied: &[Write]) {
        let recovered = self.dump.is_none() || self.problem.is_some();
        let mut confirmed = false;
        let mut kept = None;

        for write in applied {
            // A newer edit for the same control may already be on its way.
            if self.edits.get(&write.name) != Some(&write.value) {
                continue;
            }
            self.edits.remove(&write.name);

            if layout::is_write_only(&write.name) {
                self.remembered.insert(write.name.clone(), write.value);
                continue;
            }
            let actual = dump.control(&write.name).and_then(|control| control.value);
            if actual == Some(write.value) {
                confirmed = true;
            } else {
                kept = Some(layout::not_applied_hint(&write.name));
            }
        }

        self.dump = Some(dump);
        self.problem = None;
        if let Some(hint) = kept {
            self.warn(hint.into());
        } else if recovered || (confirmed && !matches!(self.status.level, Level::Info)) {
            self.rest();
        }

        if let Some(name) = self.apply_on_connect.take() {
            self.apply_profile(&name);
        }
    }

    fn shown_value(&self, control: &Control) -> i32 {
        self.known_value(control).or(control.value).unwrap_or(0)
    }

    fn set(&mut self, control: &Control, value: i32) {
        self.write(Write {
            name: control.name.clone(),
            value,
            is_bool: control.kind == ControlType::Bool,
        });
    }

    fn write(&mut self, write: Write) {
        self.edits.insert(write.name.clone(), write.value);
        self.backend.send(Request::Set(write));
    }

    /// The value of a control as a profile should see it: what the window
    /// shows, or nothing for controls the camera cannot report and the user
    /// has not set yet.
    fn known_value(&self, control: &Control) -> Option<i32> {
        let edited = self.edits.get(&control.name).copied();
        if layout::is_write_only(&control.name) {
            edited.or_else(|| self.remembered.get(&control.name).copied())
        } else {
            edited.or(control.value)
        }
    }

    fn fail(&mut self, text: String) {
        self.status = Status {
            level: Level::Error,
            text,
            expires: None,
        };
    }

    fn warn(&mut self, text: String) {
        self.status = Status {
            level: Level::Warning,
            text,
            expires: None,
        };
    }

    /// Confirms something the user did, for a few seconds.
    fn notice(&mut self, text: String) {
        self.status = Status {
            level: Level::Info,
            text,
            expires: Some(Instant::now() + NOTICE_TIME),
        };
    }

    /// Puts the connection state back in the status bar.
    fn rest(&mut self) {
        if let (None, Some(problem)) = (&self.dump, &self.problem) {
            self.fail(problem.text());
            return;
        }
        let text = match &self.dump {
            Some(dump) => match self.devices.iter().find(|device| device.path == dump.device) {
                Some(device) => format!("Connected: {} · {}", device.short_name(), dump.device),
                None => format!("Connected: {}", dump.device),
            },
            None => "No camera connected".into(),
        };
        self.status = Status {
            level: Level::Info,
            text,
            expires: None,
        };
    }

    fn expire_status(&mut self, ctx: &egui::Context) {
        if let Some(expires) = self.status.expires {
            match expires.checked_duration_since(Instant::now()) {
                Some(left) if !left.is_zero() => ctx.request_repaint_after(left),
                _ => self.rest(),
            }
        }
    }

    /// The keys that work anywhere in the window while no dialog is open.
    fn shortcuts(&mut self, ui: &mut Ui) {
        let dialog_open = self.settings_dialog
            || self.manage_dialog
            || self.name_dialog.is_some()
            || self.delete_dialog.is_some()
            || self.switch_dialog.is_some()
            || self.confirm != Confirm::None;
        if dialog_open {
            return;
        }
        let pressed = |shortcut| ui.input_mut(|input| input.consume_shortcut(shortcut));

        if pressed(&SAVE) && self.dump.is_some() {
            match self.active.as_ref().map(|profile| profile.name.clone()) {
                Some(name) if self.profile_modified() => {
                    if let Err(error) = self.save_profile(&name) {
                        self.fail(error);
                    }
                }
                Some(_) => {}
                None => self.name_dialog = Some(NameDialog::new(None)),
            }
        }
        if pressed(&PREVIEW) {
            self.toggle_preview(ui.ctx());
        }

        // Plain keys, so only while nothing is being typed.
        if self.preview_on && !ui.ctx().egui_wants_keyboard_input() {
            let (toggle, leave) = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::F),
                    input.key_pressed(egui::Key::Escape),
                )
            });
            if toggle {
                self.set_fullscreen(ui.ctx(), !self.fullscreen);
            } else if leave {
                self.set_fullscreen(ui.ctx(), false);
            }
        }
        if pressed(&SETTINGS) {
            self.open_settings();
        }
    }

    fn take_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.screenshot else {
            return;
        };

        // With the video on, wait longer so the frame rate has been measured.
        shot.frames += 1;
        if shot.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if shot.frames == if self.preview_on { 240 } else { 60 } {
            let (path, done, wake) = (shot.path.clone(), Arc::clone(&shot.done), ctx.clone());
            ctx.request_screenshot(move |picture| {
                let [width, height] = picture.resolution();
                if let Err(error) = image::save_buffer(
                    &path,
                    picture.as_raw(),
                    width as u32,
                    height as u32,
                    image::ExtendedColorType::Rgba8,
                ) {
                    eprintln!("cannot save {}: {error}", path.display());
                }
                done.store(true, Ordering::Relaxed);
                wake.request_repaint();
            });
        }
        ctx.request_repaint();
    }
}

fn theme_preference(theme: settings::Theme) -> egui::ThemePreference {
    match theme {
        settings::Theme::System => egui::ThemePreference::System,
        settings::Theme::Light => egui::ThemePreference::Light,
        settings::Theme::Dark => egui::ThemePreference::Dark,
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.handle_events();
        self.sync_settings();
        self.track_geometry(ui.ctx());
        self.shortcuts(ui);
        self.expire_status(ui.ctx());

        // In full screen the video is all there is.
        let fullscreen = self.fullscreen && self.preview_on;
        let padded =
            |ui: &Ui| egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(12, 8));
        if !fullscreen {
            egui::Panel::top("top").frame(padded(ui)).show(ui, |ui| {
                self.top_bar(ui);
                self.profile_bar(ui);
            });
        }
        self.profile_dialogs(ui);
        if !fullscreen {
            egui::Panel::bottom("status")
                .frame(padded(ui))
                .show(ui, |ui| self.status_bar(ui));
        }

        let ctx = ui.ctx().clone();
        self.sync_preview(&ctx);

        // Taken out while drawing so the rows can borrow it and still record edits.
        let dump = self.dump.take();
        let controls = |app: &mut Self, ui: &mut Ui| match &dump {
            None => app.no_camera(ui),
            Some(dump) => {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| app.sections(ui, dump));
            }
        };
        let width = ui.available_width();
        if fullscreen {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.video(ui));
        } else if !self.preview_on {
            egui::CentralPanel::default().show(ui, |ui| controls(self, ui));
        } else if width >= theme::PANEL_WIDTH + theme::MIN_VIDEO_WIDTH {
            // The controls can be widened; the video takes what is left.
            egui::Panel::right("controls")
                .resizable(true)
                .default_size(theme::PANEL_WIDTH)
                .size_range(theme::PANEL_WIDTH..=width - theme::MIN_VIDEO_WIDTH)
                .show(ui, |ui| controls(self, ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.video(ui));
        } else {
            // Too narrow for both side by side: the video goes above the controls.
            let height = (width * 9.0 / 16.0).min(ui.available_height() * 0.5);
            egui::Panel::top("video")
                .exact_size(height)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.video(ui));
            egui::CentralPanel::default().show(ui, |ui| controls(self, ui));
        }
        if let Some(dump) = &dump {
            self.dialogs(ui, dump);
        }
        self.dump = dump;

        self.take_screenshot(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_geometry();
    }
}
