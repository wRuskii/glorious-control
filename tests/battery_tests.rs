//! Battery monitoring and settings, end to end over the pretend mouse.

use glorious_control::{
    config::settings::Applied,
    device::{
        detection::Link,
        mock::MockMouse,
        worker::{ApplyJob, ApplyResult, DeviceHandle, DeviceState, Timing},
    },
    features::battery::{Charge, Reading},
    notifications::battery_alerts::{Alert, AlertSettings, BatteryAlerts},
    profiles::{Profile, Section},
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

const HOUR: Duration = Duration::from_secs(3600);
const MINUTE: Duration = Duration::from_secs(60);

fn reading(percent: u8, link: Link, taken: Instant) -> Reading {
    Reading { percent, charge: Charge::infer(link, percent), taken }
}

/// Feeds `(minutes, percent)` readings over the air and returns the alerts with their time.
fn alerts(settings: &AlertSettings, readings: &[(u32, u8)]) -> Vec<(u32, Alert)> {
    let start = Instant::now();
    let mut alerts = BatteryAlerts::default();
    readings
        .iter()
        .filter_map(|&(minutes, percent)| {
            let reading = reading(percent, Link::Wireless, start + minutes * MINUTE);
            Some((minutes, alerts.check(&reading, settings)?))
        })
        .collect()
}

#[test]
fn one_alert_per_threshold() {
    let readings = [(0, 21), (5, 20), (10, 19), (15, 11), (20, 10), (25, 9), (30, 1)];
    assert_eq!(alerts(&AlertSettings::default(), &readings), [(5, Alert::Low), (20, Alert::Critical)]);
}

#[test]
fn readings_that_go_up_and_down_do_not_repeat_alerts() {
    let readings = [(0, 20), (5, 21), (10, 20), (15, 10), (20, 11), (25, 10), (30, 22), (35, 20)];
    assert_eq!(alerts(&AlertSettings::default(), &readings), [(0, Alert::Low), (15, Alert::Critical)]);
}

#[test]
fn alerts_repeat_only_after_the_cooldown() {
    let settings = AlertSettings { cooldown_minutes: 60, ..Default::default() };
    let readings: Vec<_> = (0..=125).map(|minute| (minute, 15)).collect();
    assert_eq!(alerts(&settings, &readings), [(0, Alert::Low), (60, Alert::Low), (120, Alert::Low)]);
}

#[test]
fn no_alerts_when_disabled_or_charging() {
    let disabled = AlertSettings { enabled: false, ..Default::default() };
    assert_eq!(alerts(&disabled, &[(0, 5)]), []);
    let now = Instant::now();
    let mut alerts = BatteryAlerts::default();
    assert_eq!(alerts.check(&reading(5, Link::Wired, now), &AlertSettings::default()), None);
    assert_eq!(alerts.check(&reading(5, Link::Wireless, now), &AlertSettings::default()), Some(Alert::Critical));
}

#[test]
fn thresholds_are_configurable_and_checked() {
    let settings = AlertSettings { low_percent: 40, critical_percent: 30, ..Default::default() };
    assert_eq!(alerts(&settings, &[(0, 41), (1, 40), (2, 30)]), [(1, Alert::Low), (2, Alert::Critical)]);
    assert!(settings.validate().is_ok());
    assert!(AlertSettings { critical_percent: 40, ..settings }.validate().is_err());
    assert!(AlertSettings { critical_percent: 0, ..settings }.validate().is_err());
    assert!(AlertSettings { low_percent: 51, ..settings }.validate().is_err());
    assert!(AlertSettings { cooldown_minutes: 0, ..settings }.validate().is_err());
}

#[test]
fn charging_is_inferred_from_the_cable() {
    assert_eq!(Charge::infer(Link::Wired, 60), Charge::Charging);
    assert_eq!(Charge::infer(Link::Wired, 100), Charge::Full);
    assert_eq!(Charge::infer(Link::Wireless, 100), Charge::Discharging);
}

struct Rig {
    mouse: MockMouse,
    device: DeviceHandle,
    changes: mpsc::Receiver<()>,
}

fn rig(mouse: MockMouse, interval: Duration) -> Rig {
    let (tell, changes) = mpsc::channel();
    let backend = mouse.clone();
    let timing = Timing { settle: Duration::ZERO, reply_pause: Duration::ZERO, first_reading_retry: interval };
    let device = DeviceHandle::start(move || Box::new(backend), move || _ = tell.send(()), interval, timing).unwrap();
    Rig { mouse, device, changes }
}

impl Rig {
    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn(&DeviceState) -> bool) -> DeviceState {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let state = self.device.state();
            if done(&state) {
                return state;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(self.changes.recv_timeout(left).is_ok(), "timed out: {what}, {state:?}");
        }
    }

    fn apply(&self, sections: &[Section]) -> ApplyResult {
        let commands = Profile::new("Test").commands(sections).unwrap();
        self.device.apply(ApplyJob { what: "Test".into(), commands, applied: Applied::default() });
        self.wait("apply", |state| state.outcome.is_some());
        self.device.take_outcome().unwrap().result
    }
}

#[test]
fn reads_battery_and_firmware_on_start() {
    let rig = rig(MockMouse::new(Some(Link::Wired), 73), HOUR);
    let state = rig.wait("reading", |state| state.battery.is_some());
    let battery = state.battery.unwrap();
    assert_eq!((battery.percent, battery.charge), (73, Charge::Charging));
    assert_eq!(state.firmware.unwrap().to_string(), "0.3.8.1");
}

#[test]
fn follows_disconnection_reconnection_and_link_changes() {
    let rig = rig(MockMouse::new(Some(Link::Wireless), 50), HOUR);
    rig.wait("first reading", |state| state.battery.is_some());

    rig.mouse.state().link = None;
    rig.device.rescan();
    let state = rig.wait("disconnection", |state| state.link.is_none());
    assert!(state.battery.is_none() && state.firmware.is_none());

    rig.mouse.state().link = Some(Link::Wired);
    rig.device.rescan();
    let state = rig.wait("reconnection", |state| state.battery.is_some());
    assert_eq!(state.link, Some(Link::Wired));
    assert_eq!(state.battery.unwrap().charge, Charge::Charging);
}

#[test]
fn a_sleeping_mouse_keeps_its_last_reading() {
    let rig = rig(MockMouse::new(Some(Link::Wireless), 50), HOUR);
    rig.wait("first reading", |state| state.battery.is_some());
    rig.mouse.state().asleep = true;
    rig.device.check_battery();
    let state = rig.wait("sleep", |state| state.asleep);
    assert_eq!(state.battery.unwrap().percent, 50);
}

#[test]
fn an_impossible_percentage_is_reported_not_shown() {
    let rig = rig(MockMouse::new(Some(Link::Wireless), 200), HOUR);
    let state = rig.wait("problem", |state| state.problem.is_some());
    assert!(state.battery.is_none());
}

#[test]
fn the_battery_is_checked_at_the_interval_and_never_without_a_mouse() {
    let rig = rig(MockMouse::new(Some(Link::Wireless), 50), Duration::from_millis(20));
    let deadline = Instant::now() + Duration::from_secs(5);
    while rig.mouse.state().battery_queries < 3 {
        assert!(Instant::now() < deadline, "the battery is not being checked");
        std::thread::sleep(Duration::from_millis(5));
    }
    rig.mouse.state().link = None;
    rig.device.rescan();
    rig.wait("disconnection", |state| state.link.is_none());
    let before = rig.mouse.state().battery_queries;
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.mouse.state().battery_queries, before);
}

#[test]
fn settings_reach_the_mouse_in_order() {
    let rig = rig(MockMouse::new(Some(Link::Wired), 50), HOUR);
    rig.wait("connection", |state| state.battery.is_some());
    assert_eq!(rig.apply(&Section::ALL), ApplyResult::Confirmed(Applied::default()));
    let expected: Vec<_> =
        Profile::new("Test").commands(&Section::ALL).unwrap().iter().map(|command| *command.bytes()).collect();
    assert_eq!(rig.mouse.state().written, expected);
    assert!(!rig.device.state().busy);
}

#[test]
fn a_failed_apply_says_how_far_it_got() {
    let rig = rig(MockMouse::new(Some(Link::Wired), 50), HOUR);
    rig.wait("connection", |state| state.battery.is_some());
    rig.mouse.state().refuse = Some(0x02); // the active stage, last of the DPI commands
    assert!(matches!(rig.apply(&[Section::Dpi]), ApplyResult::Failed { done: 3, total: 4, .. }));
    rig.mouse.state().asleep = true;
    assert!(matches!(rig.apply(&[Section::Dpi]), ApplyResult::Failed { done: 0, .. }));
    rig.mouse.state().link = None;
    assert!(matches!(rig.apply(&[Section::Dpi]), ApplyResult::Failed { done: 0, .. }));
}
