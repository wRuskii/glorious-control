//! Loads and saves the TOML files.

use crate::{
    config::{read_text, settings::Settings, write_atomic},
    features::Invalid,
    profiles::Profile,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const PROFILES_MAX: usize = 64;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileList {
    #[serde(rename = "profile")]
    profiles: Vec<Profile>,
}

/// A file that is only written when its contents change.
struct Document {
    path: PathBuf,
    on_disk: Option<String>,
}

impl Document {
    fn new(path: PathBuf) -> Self {
        Self { path, on_disk: None }
    }

    /// `Ok(None)` if there is no file yet. A file that cannot be used is set aside, not
    /// overwritten, and the error says where it went.
    fn load<T: DeserializeOwned>(
        &mut self,
        validate: impl FnOnce(&T) -> Result<(), Invalid>,
    ) -> Result<Option<T>, String> {
        let text = match read_text(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(self.set_aside(&error.to_string())),
        };
        let parsed = toml::from_str::<T>(&text).map_err(|error| error.message().to_owned());
        match parsed.and_then(|value| validate(&value).map(|()| value).map_err(|why| why.0)) {
            Ok(value) => {
                self.on_disk = Some(text);
                Ok(Some(value))
            }
            Err(why) => Err(self.set_aside(&why)),
        }
    }

    fn set_aside(&self, why: &str) -> String {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        let backup = self.path.with_extension("invalid.toml");
        match fs::rename(&self.path, &backup) {
            Ok(()) => format!("{name} could not be used ({why}). It was kept as {}.", backup.display()),
            Err(error) => format!("{name} could not be used ({why}), nor renamed ({error})."),
        }
    }

    fn save<T: Serialize>(&mut self, value: &T) -> Result<(), String> {
        let text = toml::to_string_pretty(value).map_err(|error| error.to_string())?;
        if self.on_disk.as_ref() == Some(&text) {
            return Ok(());
        }
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        }
        write_atomic(&self.path, &text).map_err(|error| format!("{} was not saved: {error}", self.path.display()))?;
        self.on_disk = Some(text);
        Ok(())
    }
}

pub struct Storage {
    settings: Document,
    profiles: Document,
}

impl Storage {
    pub fn new(directory: &Path) -> Self {
        Self {
            settings: Document::new(directory.join("settings.toml")),
            profiles: Document::new(directory.join("profiles.toml")),
        }
    }

    pub fn load_settings(&mut self) -> Result<Option<Settings>, String> {
        self.settings.load(Settings::validate)
    }

    pub fn save_settings(&mut self, settings: &Settings) -> Result<(), String> {
        self.settings.save(settings)
    }

    pub fn load_profiles(&mut self) -> Result<Option<Vec<Profile>>, String> {
        let list: Option<ProfileList> = self.profiles.load(|list: &ProfileList| validate_list(&list.profiles))?;
        Ok(list.map(|list| list.profiles))
    }

    pub fn save_profiles(&mut self, profiles: &[Profile]) -> Result<(), String> {
        self.profiles.save(&ProfileList { profiles: profiles.to_vec() })
    }
}

fn validate_list(profiles: &[Profile]) -> Result<(), Invalid> {
    if profiles.is_empty() {
        return Err(Invalid("there are no profiles in it".into()));
    }
    if profiles.len() > PROFILES_MAX {
        return Err(Invalid(format!("there are more than {PROFILES_MAX} profiles")));
    }
    profiles.iter().try_for_each(Profile::validate)
}

pub fn import(path: &Path) -> Result<Profile, String> {
    let text = read_text(path).map_err(|error| error.to_string())?;
    parse_profile(&text)
}

pub fn parse_profile(text: &str) -> Result<Profile, String> {
    let profile: Profile = toml::from_str(text).map_err(|error| error.message().to_owned())?;
    profile.validate().map_err(|why| why.0)?;
    Ok(profile)
}

pub fn export(profile: &Profile, path: &Path) -> Result<(), String> {
    let text = toml::to_string_pretty(profile).map_err(|error| error.to_string())?;
    write_atomic(path, &text).map_err(|error| error.to_string())
}
