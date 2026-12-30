//! The list of profiles and the one being edited.

use crate::{
    features::Invalid,
    profiles::{NAME_MAX, Profile, storage::PROFILES_MAX, validate_name},
};

/// Always holds at least one profile, and names never repeat.
pub struct ProfileManager {
    profiles: Vec<Profile>,
    selected: usize,
}

impl ProfileManager {
    /// `selected` is the name of the profile used last.
    pub fn new(mut profiles: Vec<Profile>, selected: Option<&str>) -> Self {
        if profiles.is_empty() {
            profiles.push(Profile::new("Default"));
        }
        let mut manager = Self { profiles: Vec::with_capacity(profiles.len()), selected: 0 };
        for mut profile in profiles {
            profile.name = manager.free_name(&profile.name);
            manager.profiles.push(profile);
        }
        manager.selected =
            manager.profiles.iter().position(|profile| Some(profile.name.as_str()) == selected).unwrap_or(0);
        manager
    }

    pub fn all(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected(&self) -> &Profile {
        &self.profiles[self.selected]
    }

    pub fn selected_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.selected]
    }

    pub fn select(&mut self, index: usize) {
        if index < self.profiles.len() {
            self.selected = index;
        }
    }

    pub fn is_full(&self) -> bool {
        self.profiles.len() >= PROFILES_MAX
    }

    /// Adds a profile and selects it. If the name is taken, it gets a number.
    pub fn add(&mut self, mut profile: Profile) -> Result<(), Invalid> {
        if self.is_full() {
            return Err(Invalid(format!("there is room for {PROFILES_MAX} profiles")));
        }
        profile.validate()?;
        profile.name = self.free_name(&profile.name);
        self.profiles.push(profile);
        self.selected = self.profiles.len() - 1;
        Ok(())
    }

    pub fn rename_selected(&mut self, name: &str) -> Result<(), Invalid> {
        let name = name.trim();
        validate_name(name)?;
        if self.profiles.iter().enumerate().any(|(i, profile)| i != self.selected && profile.name == name) {
            return Err(Invalid(format!("there is already a profile called {name}")));
        }
        self.profiles[self.selected].name = name.to_owned();
        Ok(())
    }

    /// The last profile cannot be deleted.
    pub fn delete_selected(&mut self) {
        if self.profiles.len() > 1 {
            self.profiles.remove(self.selected);
            self.selected = self.selected.min(self.profiles.len() - 1);
        }
    }

    fn free_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.profiles.iter().any(|profile| profile.name == name);
        if !taken(wanted) {
            return wanted.to_owned();
        }
        let base = without_number(wanted);
        (2..)
            .map(|number| {
                let suffix = format!(" ({number})");
                let kept: String = base.chars().take(NAME_MAX - suffix.len()).collect();
                kept + &suffix
            })
            .find(|name| !taken(name))
            .expect("the numbers do not run out")
    }
}

/// Turns "Name (2)" into "Name", so that its next copy is "Name (3)" and not "Name (2) (2)".
fn without_number(name: &str) -> &str {
    name.strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(base, number)| !base.is_empty() && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .map_or(name, |(base, _)| base)
}
