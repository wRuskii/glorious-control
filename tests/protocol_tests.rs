//! Every packet the application can send, against the reference implementation (korkje/mxw).

use glorious_control::{
    device::protocol::{Command, REPORT_LEN},
    features::{
        Slot,
        buttons::{Action, Button, ButtonMap, DpiFunction, KEYS, KeyStroke, MediaFunction, MouseFunction},
        debounce::Debounce,
        dpi::DpiSettings,
        polling_rate::PollingRate,
        rgb::{Effect, Lighting, Rgb},
        sensor::{LiftOff, SleepDelay},
    },
    profiles::{Profile, Section},
};
use std::collections::HashSet;

fn slot(number: u8) -> Slot {
    Slot::try_from(number).unwrap()
}

/// `start` holds the bytes from index 3 on. The rest must be zero.
#[track_caller]
fn expect(command: &Command, start: &[u8]) {
    let mut report = [0; REPORT_LEN];
    report[3..3 + start.len()].copy_from_slice(start);
    assert_eq!(command.bytes()[..], report[..], "{command:?}");
}

#[test]
fn slots() {
    expect(&slot(2).activate(), &[2, 1, 0, 5, 2]);
    assert!(Slot::try_from(0).is_err());
    assert!(Slot::try_from(4).is_err());
}

#[test]
fn dpi() {
    let commands = DpiSettings::default().commands(slot(1)).unwrap();
    let [stages, colors, active] = &commands[..] else { panic!("{commands:?}") };
    #[rustfmt::skip]
    expect(stages, &[
        2, 0x12, 1, 1, 1, 4,
        0x01, 0x90, 0x01, 0x90, 0x03, 0x20, 0x03, 0x20, 0x06, 0x40, 0x06, 0x40, 0x0C, 0x80, 0x0C, 0x80,
    ]);
    expect(colors, &[2, 0x13, 2, 1, 1, 255, 255, 0, 0, 0, 255, 255, 0, 0, 0, 255, 0]);
    expect(active, &[2, 2, 1, 2, 1, 3]);
}

#[test]
fn dpi_outside_the_limits_is_never_sent() {
    for dpi in [0, 199, 19_001, u16::MAX] {
        let mut settings = DpiSettings::default();
        settings.stages[1].dpi = dpi;
        assert!(settings.commands(slot(1)).is_err(), "{dpi}");
    }
    for default_stage in [0, 5, 255] {
        assert!(DpiSettings { default_stage, ..Default::default() }.commands(slot(1)).is_err());
    }
}

#[test]
fn performance() {
    for (rate, ms) in PollingRate::ALL.into_iter().zip([8, 4, 2, 1]) {
        expect(&rate.command(), &[2, 1, 1, 0, ms]);
        assert_eq!(rate.hz(), 1000 / u16::from(ms));
    }
    expect(&Debounce::default().command(slot(3)), &[2, 1, 0, 8, 3, 10]);
    expect(&LiftOff::OneMm.command(), &[2, 1, 1, 7, 0]);
    expect(&LiftOff::TwoMm.command(), &[2, 1, 1, 7, 1]);
    expect(&SleepDelay::Minutes(5).command().unwrap().unwrap(), &[2, 2, 0, 7, 0x01, 0x2C]);
    expect(&SleepDelay::Never.command().unwrap().unwrap(), &[2, 2, 0, 7, 0xFF, 0xFF]);
    assert_eq!(SleepDelay::Unchanged.command(), Ok(None));
    assert!(SleepDelay::Minutes(0).command().is_err());
    assert!(SleepDelay::Minutes(61).command().is_err());
}

#[test]
fn unsupported_performance_values_do_not_exist() {
    assert!([0, 60, 333, 2000, 8000].into_iter().all(|hz| PollingRate::try_from(hz).is_err()));
    assert!([0, 3, 17, 255].into_iter().all(|ms| Debounce::try_from(ms).is_err()));
    assert!((4..=16).all(|ms| Debounce::try_from(ms).is_ok()));
}

fn effect(effect: Effect, speed: u8, colors: &[Rgb]) -> Command {
    let lighting = Lighting { effect, speed, colors: colors.to_vec(), ..Default::default() };
    lighting.commands(slot(1)).unwrap()[0].clone()
}

#[test]
fn lighting() {
    const RED: Rgb = Rgb([255, 1, 2]);
    const BLUE: Rgb = Rgb([3, 4, 255]);
    expect(&effect(Effect::Off, 40, &[]), &[2, 5, 2, 0, 1, 0xFF, 0]);
    expect(&effect(Effect::Glorious, 40, &[RED]), &[2, 5, 2, 0, 1, 0xFF, 1, 0, 13]);
    expect(&effect(Effect::SeamlessBreathing, 40, &[]), &[2, 5, 2, 0, 1, 0xFF, 2, 0, 13, 0xFF]);
    expect(&effect(Effect::Breathing, 0, &[RED, BLUE]), &[2, 11, 2, 0, 1, 0xFF, 3, 0, 21, 255, 1, 2, 3, 4, 255]);
    expect(&effect(Effect::SingleColor, 40, &[RED, BLUE]), &[2, 8, 2, 0, 1, 0xFF, 4, 0, 0, 255, 1, 2]);
    expect(&effect(Effect::BreathingSingleColor, 100, &[BLUE]), &[2, 8, 2, 0, 1, 0xFF, 5, 0, 1, 3, 4, 255]);
    expect(&effect(Effect::Tail, 40, &[]), &[2, 5, 2, 0, 1, 0xFF, 6, 0, 13]);
    expect(&effect(Effect::Rave, 40, &[RED]), &[2, 8, 2, 0, 1, 0xFF, 7, 0, 130, 255, 1, 2]);
    expect(&effect(Effect::Wave, 0, &[]), &[2, 5, 2, 0, 1, 0xFF, 8, 0, 210]);

    let lighting = Lighting { brightness_wired: 200, brightness_wireless: 90, ..Default::default() };
    let commands = lighting.commands(slot(1)).unwrap();
    expect(&commands[1], &[2, 2, 2, 2, 1, 200]);
    expect(&commands[2], &[2, 2, 2, 2, 0, 90]);
}

#[test]
fn invalid_lighting_is_never_sent() {
    let base = Lighting::default();
    let bad = [
        Lighting { speed: 101, ..base.clone() },
        Lighting { colors: vec![Rgb::WHITE; 7], ..base.clone() },
        Lighting { effect: Effect::Breathing, colors: vec![Rgb::WHITE], ..base.clone() },
        Lighting { effect: Effect::SingleColor, colors: vec![], ..base },
    ];
    assert!(bad.iter().all(|lighting| lighting.commands(slot(1)).is_err()));
}

#[track_caller]
fn expect_bind(button: Button, action: Action, id: u8, function: [u8; 4]) {
    let mut map = ButtonMap::default();
    // Keeps a left click somewhere while the left button is tested.
    *map.get_mut(if button == Button::Middle { Button::Right } else { Button::Middle }) =
        Action::Mouse(MouseFunction::Left);
    *map.get_mut(button) = action;
    let commands = map.commands(slot(1)).unwrap();
    let command = commands.iter().find(|command| command.bytes()[8] == id).unwrap();
    let [a, b, c, d] = function;
    expect(command, &[2, 9, 3, 0, 1, id, 0, a, b, c, d]);
}

#[test]
fn buttons() {
    use Action::*;
    expect_bind(Button::Left, Mouse(MouseFunction::Right), 1, [1, 1, 2, 0]);
    expect_bind(Button::Right, Mouse(MouseFunction::Back), 2, [1, 1, 4, 0]);
    expect_bind(Button::Middle, Disabled, 3, [0; 4]);
    expect_bind(Button::Back, Mouse(MouseFunction::NextSlot), 4, [8, 1, 4, 0]);
    expect_bind(Button::Back, Mouse(MouseFunction::PreviousSlot), 4, [8, 1, 3, 0]);
    expect_bind(Button::Forward, Mouse(MouseFunction::ShowBattery), 5, [12, 1, 1, 0]);
    expect_bind(Button::ScrollUp, Mouse(MouseFunction::ScrollDown), 16, [1, 1, 17, 0]);
    expect_bind(Button::ScrollDown, Media(MediaFunction::Player), 17, [5, 2, 1, 131]);
    expect_bind(Button::Dpi, Dpi(DpiFunction::CycleUp), 20, [7, 1, 6, 0]);
    expect_bind(Button::Dpi, Media(MediaFunction::VolumeUp), 20, [5, 2, 0, 233]);
    expect_bind(Button::Forward, Key(KeyStroke { usage: 4, modifiers: 3 }), 5, [4, 2, 3, 4]);
}

#[test]
fn button_maps_that_could_lock_the_user_out_are_never_sent() {
    let mut map = ButtonMap { left: Action::Disabled, ..Default::default() };
    assert!(map.commands(slot(1)).is_err());
    map.scroll_up = Action::Mouse(MouseFunction::Left);
    assert!(map.commands(slot(1)).is_err());
    map.right = Action::Mouse(MouseFunction::Left);
    assert!(map.commands(slot(1)).is_ok());
}

#[test]
fn keys_the_mouse_cannot_send_are_rejected() {
    let map = |usage, modifiers| ButtonMap { back: Action::Key(KeyStroke { usage, modifiers }), ..Default::default() };
    for (usage, modifiers) in [(0, 0), (1, 0), (0x32, 0), (0x66, 0), (0x68, 0), (0xE0, 0), (4, 0x10)] {
        assert!(map(usage, modifiers).validate().is_err(), "{usage:#x} {modifiers:#x}");
    }
    assert!(KEYS.iter().all(|(usage, _)| map(*usage, 0x0F).validate().is_ok()));
    assert!(map(0, 1).validate().is_ok());
}

#[test]
fn keys_do_not_repeat() {
    assert_eq!(KEYS.iter().map(|key| key.0).collect::<HashSet<_>>().len(), KEYS.len());
    assert_eq!(KEYS.iter().map(|key| key.1).collect::<HashSet<_>>().len(), KEYS.len());
    assert_eq!(KeyStroke { usage: 4, modifiers: 3 }.label(), "Ctrl + Shift + A");
}

#[test]
fn a_profile_sends_only_the_sections_asked_for() {
    let mut profile = Profile::new("Test");
    profile.slot = slot(2);
    let ids = |sections: &[Section]| -> Vec<[u8; 2]> {
        profile.commands(sections).unwrap().iter().map(|c| [c.bytes()[5], c.bytes()[6]]).collect()
    };
    assert_eq!(ids(&[]), [[0, 5]]);
    assert_eq!(ids(&[Section::Dpi]), [[0, 5], [1, 1], [2, 1], [1, 2]]);
    assert_eq!(ids(&[Section::Performance]), [[0, 5], [1, 0], [1, 7], [0, 8]]);
    assert_eq!(ids(&[Section::Lighting]), [[0, 5], [2, 0], [2, 2], [2, 2]]);
    assert_eq!(ids(&[Section::Buttons]), [[[0, 5]].as_slice(), &[[3, 0]; 8]].concat());
    assert_eq!(ids(&Section::ALL).len(), 1 + 3 + 3 + 8 + 3);
}
