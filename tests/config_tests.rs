//! Profiles and settings on disk, including damaged and hostile files.

use glorious_control::{
    config::{
        FILE_MAX,
        settings::{Applied, Settings},
        write_atomic,
    },
    features::{
        Slot,
        buttons::{Action, KeyStroke},
        rgb::{Effect, Rgb},
        sensor::SleepDelay,
    },
    profiles::{
        NAME_MAX, Profile,
        manager::ProfileManager,
        storage::{self, PROFILES_MAX, Storage, parse_profile},
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// A directory of its own for each test, removed at the end.
struct Directory(PathBuf);

impl Directory {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("glorious-control-{}-{test}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn custom_profile() -> Profile {
    let mut profile = Profile::new("Juegos ñ 🎮");
    profile.slot = Slot::try_from(3).unwrap();
    profile.dpi.stages[0].dpi = 950;
    profile.dpi.default_stage = 1;
    profile.performance.sleep = SleepDelay::Minutes(15);
    profile.lighting.effect = Effect::Rave;
    profile.lighting.colors = vec![Rgb([1, 2, 3])];
    profile.buttons.back = Action::Key(KeyStroke { usage: 4, modifiers: 1 });
    profile.buttons.forward = Action::Disabled;
    profile
}

#[test]
fn everything_survives_a_round_trip() {
    let directory = Directory::new("round-trip");
    let settings = Settings {
        selected_profile: Some("Juegos".into()),
        battery_check_minutes: 7,
        applied: Applied { dpi: Some(950), ..Default::default() },
        ..Default::default()
    };
    let profiles = [Profile::new("Default"), custom_profile()];
    let mut storage = Storage::new(&directory.0);
    storage.save_settings(&settings).unwrap();
    storage.save_profiles(&profiles).unwrap();

    let mut storage = Storage::new(&directory.0);
    assert_eq!(storage.load_settings().unwrap().unwrap(), settings);
    assert_eq!(storage.load_profiles().unwrap().unwrap(), profiles);
}

#[test]
fn missing_files_are_not_an_error() {
    let directory = Directory::new("missing");
    let mut storage = Storage::new(&directory.0);
    assert_eq!(storage.load_settings(), Ok(None));
    assert_eq!(storage.load_profiles(), Ok(None));
}

#[test]
fn unchanged_data_is_not_written_again() {
    let directory = Directory::new("unchanged");
    let mut storage = Storage::new(&directory.0);
    storage.save_settings(&Settings::default()).unwrap();
    fs::remove_file(directory.file("settings.toml")).unwrap();
    storage.save_settings(&Settings::default()).unwrap();
    assert!(!directory.file("settings.toml").exists());
}

#[test]
fn unusable_files_are_kept_aside() {
    let directory = Directory::new("unusable");
    let bad_files: [(&str, &[u8]); 5] = [
        ("not toml", b"\x00\x01 {{{"),
        ("not utf-8", &[0xFF, 0xFE, 0x00]),
        ("empty list", b"profile = []"),
        ("unknown field", b"[[profile]]\nname = \"a\"\nfirmware = \"x\""),
        ("out of range", b"[[profile]]\nname = \"a\"\nslot = 9"),
    ];
    for (what, contents) in bad_files {
        fs::write(directory.file("profiles.toml"), contents).unwrap();
        assert!(Storage::new(&directory.0).load_profiles().is_err(), "{what}");
        assert!(!directory.file("profiles.toml").exists(), "{what}");
        assert_eq!(fs::read(directory.file("profiles.invalid.toml")).unwrap(), contents, "{what}");
    }
}

#[test]
fn huge_files_are_rejected() {
    let directory = Directory::new("huge");
    fs::write(directory.file("huge.toml"), "#".repeat(FILE_MAX as usize + 1)).unwrap();
    assert!(storage::import(&directory.file("huge.toml")).unwrap_err().contains("too large"));
    let list = "[[profile]]\nname = \"a\"\n".repeat(PROFILES_MAX + 1);
    fs::write(directory.file("profiles.toml"), list).unwrap();
    assert!(Storage::new(&directory.0).load_profiles().is_err());
}

#[test]
fn invalid_settings_are_rejected() {
    let directory = Directory::new("settings");
    for text in [
        "battery_check_minutes = 0",
        "battery_check_minutes = 99999999",
        "[battery_alerts]\nlow_percent = 5\ncritical_percent = 10",
        "[battery_alerts]\ncooldown_minutes = 0",
        "run_at_start = \"calc.exe\"",
    ] {
        fs::write(directory.file("settings.toml"), text).unwrap();
        assert!(Storage::new(&directory.0).load_settings().is_err(), "{text}");
    }
}

#[test]
fn profiles_with_values_the_mouse_does_not_take_are_rejected() {
    assert_eq!(parse_profile("name = \"a\""), Ok(Profile::new("a")));
    let good = toml::to_string(&custom_profile()).unwrap();
    assert_eq!(parse_profile(&good), Ok(custom_profile()));
    for (from, to) in [
        ("dpi = 950", "dpi = 50"),
        ("dpi = 950", "dpi = 19050"),
        ("dpi = 950", "dpi = -1"),
        ("dpi = 950", "dpi = 95000"),
        ("default_stage = 1", "default_stage = 0"),
        ("polling_rate = 1000", "polling_rate = 8000"),
        ("debounce_ms = 10", "debounce_ms = 0"),
        ("minutes = 15", "minutes = 0"),
        ("speed = 40", "speed = 101"),
        ("#010203", "010203"),
        ("#010203", "#+10203"),
        ("#010203", "#ñ0203"),
        ("effect = \"rave\"", "effect = \"strobe\""),
        ("usage = 4", "usage = 104"),
        ("name = \"Juegos ñ 🎮\"", "name = \"  \""),
        ("name = \"Juegos ñ 🎮\"", "name = \"a\\u0000b\""),
    ] {
        assert!(good.contains(from), "{from} is not in:\n{good}");
        assert!(parse_profile(&good.replacen(from, to, 1)).is_err(), "{to}");
    }
}

#[test]
fn export_and_import() {
    let directory = Directory::new("export");
    let path = directory.file("mine.toml");
    storage::export(&custom_profile(), &path).unwrap();
    assert_eq!(storage::import(&path), Ok(custom_profile()));
    assert!(storage::import(Path::new("does/not/exist.toml")).is_err());
}

#[test]
fn a_failed_write_keeps_the_old_file() {
    let directory = Directory::new("atomic");
    let path = directory.file("file.toml");
    write_atomic(&path, "old").unwrap();
    // A directory with the temporary name makes the write fail.
    fs::create_dir(directory.file("file.toml.tmp")).unwrap();
    assert!(write_atomic(&path, "new").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "old");
}

#[test]
fn the_manager_keeps_names_unique_and_one_profile() {
    let mut manager = ProfileManager::new(vec![], None);
    assert_eq!(manager.selected().name, "Default");
    manager.delete_selected();
    assert_eq!(manager.all().len(), 1);

    manager.add(Profile::new("Default")).unwrap();
    assert_eq!(manager.selected().name, "Default (2)");
    manager.add(manager.selected().clone()).unwrap();
    assert_eq!(manager.selected().name, "Default (3)");
    manager.add(Profile::new("(2)")).unwrap();
    assert_eq!(manager.selected().name, "(2)");
    manager.delete_selected();
    manager.delete_selected();
    assert!(manager.rename_selected("Default").is_err());
    assert!(manager.rename_selected(" ").is_err());
    manager.rename_selected("  FPS ").unwrap();
    assert_eq!(manager.selected().name, "FPS");
    manager.delete_selected();
    assert_eq!(manager.selected_index(), 0);

    let long = "x".repeat(NAME_MAX);
    manager.add(Profile::new(&long)).unwrap();
    manager.add(Profile::new(&long)).unwrap();
    assert!(manager.selected().validate().is_ok());
    while !manager.is_full() {
        manager.add(Profile::new("More")).unwrap();
    }
    assert!(manager.add(Profile::new("More")).is_err());
}

#[test]
fn the_last_profile_is_selected_again() {
    let profiles = || vec![Profile::new("A"), Profile::new("B"), Profile::new("B")];
    assert_eq!(ProfileManager::new(profiles(), Some("B")).selected_index(), 1);
    assert_eq!(ProfileManager::new(profiles(), Some("gone")).selected_index(), 0);
    assert_eq!(ProfileManager::new(profiles(), None).all()[2].name, "B (2)");
}
