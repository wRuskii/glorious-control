//! The application without its window: it joins the mouse, the files, the tray icon and the
//! notifications. Everything here runs on the main thread, one event at a time.

use crate::{
    logging,
    platform::{Event, Shell, icon::Look},
};
use eframe::egui::{Context, ViewportCommand};
use glorious_control::{
    config::settings::{Applied, Settings},
    device::{
        detection::Link,
        hid::{Backend, HidBackend},
        mock::MockMouse,
        worker::{ApplyJob, ApplyResult, DeviceHandle, DeviceState, Timing},
    },
    features::battery::{Charge, Reading},
    notifications::battery_alerts::{Alert, BatteryAlerts},
    profiles::{Profile, Section, manager::ProfileManager, storage::Storage},
};
use std::{fs, path::PathBuf, time::Instant};

pub struct Message {
    pub text: String,
    pub is_error: bool,
}

pub struct Core {
    pub settings: Settings,
    pub profiles: ProfileManager,
    pub device: DeviceState,
    pub message: Option<Message>,
    pub data_dir: PathBuf,
    pub is_demo: bool,
    handle: DeviceHandle,
    storage: Storage,
    alerts: BatteryAlerts,
    /// When the last battery reading that was looked at was taken.
    last_reading: Option<Instant>,
    /// Sections being written to the mouse.
    applying: Vec<Section>,
    shell: Shell,
    /// Set while the window is open.
    window: Option<Context>,
    wants_window: bool,
    quit: bool,
}

impl Core {
    pub fn new(shell: Shell, data_dir: PathBuf, demo: Option<u8>, hidden: bool) -> Result<Self, String> {
        fs::create_dir_all(&data_dir).map_err(|error| format!("{} cannot be used: {error}", data_dir.display()))?;
        let mut storage = Storage::new(&data_dir);
        let mut problems = Vec::new();
        let settings = storage.load_settings().unwrap_or_else(|why| {
            problems.push(why);
            None
        });
        let settings = settings.unwrap_or_default();
        logging::start(data_dir.join("glorious-control.log"), settings.log_level.filter());
        let profiles = storage.load_profiles().unwrap_or_else(|why| {
            problems.push(why);
            None
        });
        let profiles = ProfileManager::new(profiles.unwrap_or_default(), settings.selected_profile.as_deref());

        let backend = move || -> Box<dyn Backend> {
            match demo {
                Some(percent) => Box::new(MockMouse::new(Some(Link::Wireless), percent)),
                None => Box::new(HidBackend::default()),
            }
        };
        let waker = shell.waker();
        let handle =
            DeviceHandle::start(backend, move || waker.device_state(), settings.battery_interval(), Timing::default())
                .map_err(|error| format!("The device thread could not start: {error}"))?;

        let mut core = Self {
            wants_window: !(hidden || settings.start_hidden),
            settings,
            profiles,
            device: DeviceState::default(),
            message: None,
            data_dir,
            is_demo: demo.is_some(),
            handle,
            storage,
            alerts: BatteryAlerts::default(),
            last_reading: None,
            applying: Vec::new(),
            shell,
            window: None,
            quit: false,
        };
        if !problems.is_empty() {
            log::warn!("event=unusable_files count={}", problems.len());
            core.error(problems.join(" "));
            // Otherwise nobody would know until the window is opened.
            core.wants_window = true;
        }
        Ok(core)
    }

    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::OpenWindow => match &self.window {
                Some(window) => {
                    window.send_viewport_cmd(ViewportCommand::Minimized(false));
                    window.send_viewport_cmd(ViewportCommand::Focus);
                    window.request_repaint();
                }
                None => self.wants_window = true,
            },
            Event::Quit => {
                self.quit = true;
                if let Some(window) = &self.window {
                    window.send_viewport_cmd(ViewportCommand::Close);
                    window.request_repaint();
                }
            }
            Event::DeviceChanged => self.handle.rescan(),
            Event::DeviceState => self.device_news(),
            Event::SessionEnding => self.save(),
        }
    }

    pub fn wants_window(&self) -> bool {
        self.wants_window
    }

    pub fn take_open_request(&mut self) -> bool {
        std::mem::take(&mut self.wants_window)
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn window_opened(&mut self, window: Context) {
        self.window = Some(window);
    }

    pub fn window_closed(&mut self, result: Result<(), String>) {
        self.window = None;
        if let Err(error) = result {
            log::error!("event=window_failed error={error:?}");
            self.shell.notify("The window could not be opened", &error, true);
        } else if !self.settings.keep_running {
            self.quit = true;
        } else if !self.quit && !self.settings.keep_running_explained {
            self.settings.keep_running_explained = true;
            self.shell.notify(
                "Glorious Control is still running",
                "It watches the battery from the notification area. Right-click its icon to quit.",
                false,
            );
        }
        self.message = None;
        self.save();
        // With the window closed, nobody would see it there.
        if let Some(Message { text, is_error: true }) = &self.message {
            self.shell.notify("Some changes were not saved", text, true);
        }
    }

    fn device_news(&mut self) {
        self.device = self.handle.state();
        if let Some(outcome) = self.handle.take_outcome() {
            self.message = Some(Message {
                text: outcome.to_string(),
                is_error: !matches!(outcome.result, ApplyResult::Confirmed(_)),
            });
            let sections = std::mem::take(&mut self.applying);
            match outcome.result {
                ApplyResult::Confirmed(applied) | ApplyResult::Unconfirmed { applied, .. } => {
                    self.settings.applied = applied;
                }
                ApplyResult::Failed { done: 0, .. } => {}
                // Some of it is in the mouse and some is not.
                ApplyResult::Failed { .. } => forget(&mut self.settings.applied, &sections),
            }
            self.save();
        }
        if let Some(reading) = self.device.battery
            && self.last_reading != Some(reading.taken)
        {
            self.last_reading = Some(reading.taken);
            if let Some(alert) = self.alerts.check(&reading, &self.settings.battery_alerts) {
                self.show_alert(alert, reading.percent);
            }
        }
        self.update_tray();
        if let Some(window) = &self.window {
            window.request_repaint();
        }
    }

    fn show_alert(&self, alert: Alert, percent: u8) {
        log::info!("event=battery_alert kind={alert:?} percent={percent}");
        let (title, text, urgent) = match alert {
            Alert::Low => ("Mouse battery low", format!("{percent} % left. Connect the cable when you can."), false),
            Alert::Critical => ("Mouse battery critical", format!("Only {percent} % left. Connect the cable."), true),
        };
        self.shell.notify(title, &text, urgent);
    }

    fn update_tray(&self) {
        let (look, status) = match (self.device.link, self.device.battery) {
            (None, _) => (Look::Disconnected, "not connected".to_owned()),
            (Some(_), None) if self.device.asleep => (Look::Unknown, "asleep or off".to_owned()),
            (Some(_), None) => (Look::Unknown, "battery unknown".to_owned()),
            (Some(_), Some(Reading { percent, charge, .. })) => {
                let charging = charge != Charge::Discharging;
                let low = percent <= self.settings.battery_alerts.low_percent;
                (Look::Battery { percent, charging, low }, format!("{percent} %, {}", charge.label().to_lowercase()))
            }
        };
        let demo = if self.is_demo { " (demo)" } else { "" };
        self.shell.set_tray(look, &format!("Model D Wireless{demo}: {status}"));
    }

    pub fn check_battery(&self) {
        self.handle.check_battery();
    }

    /// Why the selected profile cannot be applied now, if there is a reason.
    pub fn apply_obstacle(&self, sections: &[Section]) -> Option<String> {
        if self.device.link.is_none() {
            return Some("The mouse is not connected.".into());
        }
        if self.device.busy {
            return Some("Sending...".into());
        }
        self.profiles.selected().commands(sections).err().map(|why| format!("Not possible: {why}."))
    }

    /// Writes parts of the selected profile to the mouse.
    pub fn apply(&mut self, sections: &[Section]) {
        let profile = self.profiles.selected();
        let commands = match profile.commands(sections) {
            Ok(commands) => commands,
            Err(why) => return self.error(why.to_string()),
        };
        let what = match sections {
            [section] => format!("{}, {}", profile.name, section.label()),
            _ => profile.name.clone(),
        };
        let applied = after_applying(&self.settings.applied, profile, sections);
        self.message = None;
        self.applying = sections.to_vec();
        self.handle.apply(ApplyJob { what, commands, applied });
        self.device.busy = true;
        self.save();
    }

    /// Writes what changed to disk.
    pub fn save(&mut self) {
        self.settings.selected_profile = Some(self.profiles.selected().name.clone());
        // An unfinished edit is not saved, so that the file can always be loaded again.
        let saved = match self.profiles.all().iter().find_map(|profile| profile.validate().err()) {
            Some(why) => Err(format!("The profiles were not saved: {why}.")),
            None => self.storage.save_profiles(self.profiles.all()),
        };
        let saved = saved.and(self.settings.validate().map_err(|why| format!("The settings were not saved: {why}.")));
        if let Err(why) = saved.and_then(|()| self.storage.save_settings(&self.settings)) {
            log::warn!("event=save_failed");
            self.error(why);
        }
    }

    pub fn settings_changed(&mut self) {
        log::set_max_level(self.settings.log_level.filter());
        self.handle.set_battery_interval(self.settings.battery_interval());
        self.update_tray();
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), is_error: false });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), is_error: true });
    }
}

/// What the mouse will have once `sections` of `profile` are written.
fn after_applying(before: &Applied, profile: &Profile, sections: &[Section]) -> Applied {
    let mut applied = before.clone();
    applied.profile = Some(profile.name.clone());
    for section in sections {
        match section {
            Section::Dpi => applied.dpi = profile.dpi.default_dpi(),
            Section::Performance => {
                applied.polling_hz = Some(profile.performance.polling_rate.hz());
                applied.debounce_ms = Some(profile.performance.debounce_ms.ms());
            }
            Section::Buttons | Section::Lighting => {}
        }
    }
    applied
}

fn forget(applied: &mut Applied, sections: &[Section]) {
    if sections.contains(&Section::Dpi) {
        applied.dpi = None;
    }
    if sections.contains(&Section::Performance) {
        applied.polling_hz = None;
        applied.debounce_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_only_what_was_applied() {
        let profile = Profile::new("Test");
        let applied = after_applying(&Applied::default(), &profile, &[Section::Dpi]);
        assert_eq!((applied.dpi, applied.polling_hz), (Some(1600), None));
        let mut applied = after_applying(&applied, &profile, &[Section::Performance, Section::Buttons]);
        assert_eq!((applied.dpi, applied.polling_hz, applied.debounce_ms), (Some(1600), Some(1000), Some(10)));
        forget(&mut applied, &[Section::Dpi]);
        assert_eq!((applied.dpi, applied.polling_hz), (None, Some(1000)));
    }
}
