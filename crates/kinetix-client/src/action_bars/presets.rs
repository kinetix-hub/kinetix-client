// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the buttons do and which keys there are, by the name that the player gave to each set of them. Every character
//! can use all of them. Each one has its own file.

use std::path::Path;

use toml::{Table, Value as Toml};

use super::board::{Buttons, OWN, kept_buttons, read_buttons};
use super::vocations;
use crate::hotkeys::{Does, Hotkeys};
use crate::settings::{Kept, file_named};

const FOLDER: &str = "hotkeys";
const MOST: usize = 50;
/// Files looked at to find them.
const MOST_FILES: usize = 500;
/// Letters of a name.
const LONGEST: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preset {
    pub name: String,
    pub buttons: Buttons,
    pub keys: Hotkeys,
}

impl Preset {
    pub fn read(name: &str, kept: &Table) -> Self {
        let mut new = Self {
            name: name.to_owned(),
            buttons: kept.get("buttons").map(read_buttons).unwrap_or_default(),
            keys: kept.get("keys").map(Hotkeys::read).unwrap_or_default(),
        };
        new.forget_keyless();
        new
    }

    fn kept(&self) -> Table {
        let parts =
            [("name", self.name.clone().into()), ("buttons", kept_buttons(&self.buttons)), ("keys", self.keys.kept())];
        parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()
    }

    /// An action that no button does is nothing without a key.
    // ASSUMED(15.40): in the file of the official client such an action is only written together with its key.
    pub fn forget_keyless(&mut self) {
        let has_key = |place: (u8, u8)| {
            let is_it = |does: Does| matches!(does, Does::Press(slot) if (slot.bar, slot.button) == place);
            [true, false].into_iter().any(|is_chat_on| self.keys.all(is_chat_on).any(is_it))
        };
        self.buttons.retain(|&place, _| place.0 != OWN || has_key(place));
    }
}

/// Always with one at least, by name.
#[derive(Default)]
pub struct Presets {
    /// Nowhere in tests and proofs.
    kept: Option<Kept>,
    all: Vec<Preset>,
}

fn tell(result: anyhow::Result<()>) {
    if let Err(error) = result {
        eprintln!("the hotkeys could not be saved: {error:#}");
    }
}

impl Presets {
    /// The ones of the vocations are there the first time.
    pub fn open(kept: Option<&Kept>) -> Self {
        let mut new = Self { kept: kept.cloned(), all: Vec::new() };
        let files = kept.and_then(Kept::folder).and_then(|folder| std::fs::read_dir(folder.join(FOLDER)).ok());
        for file in files.into_iter().flatten().flatten().take(MOST_FILES) {
            let table = file.file_name().to_str().and_then(|file| new.file(file)).and_then(|kept| kept.all());
            let Some(table) = table else { continue };
            let name = table.get("name").and_then(Toml::as_str).unwrap_or_default().to_owned();
            // The name has to be the one of this file, which anyone can change.
            if file_named("preset", &name).is_some_and(|own| file.file_name() == *own) && new.is_free(&name, None) {
                new.all.push(Preset::read(&name, &table));
            }
        }
        if new.all.is_empty() {
            new.all.extend(vocations::presets());
            new.all.iter().for_each(|preset| new.save(preset));
        }
        new.sort();
        new
    }

    fn file(&self, file: &str) -> Option<Kept> {
        self.kept.as_ref()?.beside(&Path::new(FOLDER).join(file))
    }

    fn sort(&mut self) {
        self.all.sort_by_key(|preset| preset.name.to_lowercase());
    }

    fn save(&self, preset: &Preset) {
        if let Some(kept) = file_named("preset", &preset.name).and_then(|file| self.file(&file)) {
            tell(kept.write(&preset.kept()));
        }
    }

    fn erase(&self, name: &str) {
        if let Some(kept) = file_named("preset", name).and_then(|file| self.file(&file)) {
            tell(kept.forget());
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|preset| preset.name.as_str())
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_full(&self) -> bool {
        self.all.len() >= MOST
    }

    /// Capital letters make no difference.
    pub fn get(&self, name: &str) -> Option<&Preset> {
        let name = name.to_lowercase();
        self.all.iter().find(|preset| preset.name.to_lowercase() == name)
    }

    pub fn all(&self) -> &[Preset] {
        &self.all
    }

    /// Whether a name can be given to a new one, or to `own` in the place of its name.
    pub fn is_free(&self, name: &str, own: Option<&str>) -> bool {
        let is_good = name.trim() == name && name.chars().count() <= LONGEST && !name.chars().any(char::is_control);
        let is_of_other = self.get(name).is_some_and(|other| Some(other.name.as_str()) != own);
        is_good && file_named("preset", name).is_some() && !is_of_other && (own.is_some() || !self.is_full())
    }

    /// Changes the one with the same name.
    pub fn put(&mut self, preset: Preset) {
        if let Some(own) = self.all.iter_mut().find(|own| own.name == preset.name).filter(|own| **own != preset) {
            *own = preset.clone();
            self.save(&preset);
        }
    }

    /// Returns whether its name could be given.
    pub fn add(&mut self, preset: Preset) -> bool {
        let is_free = self.is_free(&preset.name, None);
        if is_free {
            self.save(&preset);
            self.all.push(preset);
            self.sort();
        }
        is_free
    }

    pub fn rename(&mut self, name: &str, new: &str) -> bool {
        if !self.is_free(new, Some(name)) {
            return false;
        }
        let Some(own) = self.all.iter_mut().find(|own| own.name == name) else { return false };
        new.clone_into(&mut own.name);
        let own = own.clone();
        if file_named("preset", name) != file_named("preset", new) {
            self.erase(name);
        }
        self.save(&own);
        self.sort();
        true
    }

    /// The last one stays.
    pub fn remove(&mut self, name: &str) -> bool {
        let can_go = self.all.len() > 1 && self.all.iter().any(|own| own.name == name);
        if can_go {
            self.all.retain(|own| own.name != name);
            self.erase(name);
        }
        can_go
    }

    /// Goes back to what there was, except for the buttons that are seen: those are not changed in the options.
    pub fn restore(&mut self, before: Vec<Preset>) {
        let now = std::mem::replace(&mut self.all, before);
        let gone = now.iter().filter(|preset| self.get(&preset.name).is_none());
        gone.for_each(|preset| self.erase(&preset.name));
        for preset in &mut self.all {
            if let Some(now) = now.iter().find(|now| now.name == preset.name) {
                preset.buttons.retain(|(bar, _), _| *bar == OWN);
                let seen = now.buttons.iter().filter(|((bar, _), _)| *bar != OWN);
                preset.buttons.extend(seen.map(|(place, button)| (*place, button.clone())));
            }
        }
        let changed = self.all.iter().filter(|preset| !now.contains(preset));
        changed.for_each(|preset| self.save(preset));
    }

    /// The one after `name`, or before it, going around.
    pub fn beside(&self, name: &str, is_after: bool) -> Option<&str> {
        let place = self.names().position(|own| own == name)?;
        let step = if is_after { 1 } else { self.all.len() - 1 };
        self.all.get((place + step) % self.all.len()).map(|preset| preset.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_bars::board::{Action, Button, Slot, Toward};
    use crate::hotkeys::Combo;

    fn names(presets: &Presets) -> Vec<&str> {
        presets.names().collect()
    }

    #[test]
    fn they_are_kept_each_in_its_file() {
        let folder = std::env::temp_dir().join(format!("kinetix-presets-{}", std::process::id()));
        let kept = Kept::open(Some(folder.clone()));
        let mut presets = Presets::open(Some(&kept));
        assert_eq!(names(&presets), ["Druid", "Knight", "Monk", "Paladin", "Sorcerer"]);
        let mut hunt = Preset { name: "Hunt: ../é".into(), ..presets.get("druid").unwrap().clone() };
        let own = Button::One(Action::say("hi", true, Toward::Ahead).unwrap());
        hunt.buttons.insert((OWN, 1), own.clone());
        hunt.buttons.insert((OWN, 2), own);
        hunt.keys.give(Does::Press(Slot::new(OWN, 1)), 1, Combo::read("Ctrl+1"), false);
        assert!(presets.add(hunt.clone()) && !presets.add(hunt.clone()));
        assert!(presets.remove("Monk") && presets.rename("Knight", "KNIGHT") && !presets.rename("Druid", "knight"));
        let again = Presets::open(Some(&kept));
        assert_eq!(names(&again), ["Druid", "Hunt: ../é", "KNIGHT", "Paladin", "Sorcerer"]);
        hunt.forget_keyless();
        assert_eq!((again.get(&hunt.name), hunt.buttons.contains_key(&(OWN, 2))), (Some(&hunt), false));
        assert_eq!(std::fs::read_dir(folder.join(FOLDER)).unwrap().count(), 5);

        std::fs::write(folder.join(FOLDER).join("preset-druid.toml"), "name = \"Paladin\"").unwrap();
        std::fs::write(folder.join(FOLDER).join("preset-knight.toml"), "nothing").unwrap();
        assert_eq!(names(&Presets::open(Some(&kept))), ["Hunt: ../é", "Paladin", "Sorcerer"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_name_is_of_only_one_and_the_last_one_stays() {
        let mut presets = Presets::open(None);
        for name in ["", " a", "a\n", "DRUID", &"a".repeat(31)] {
            assert!(!presets.is_free(name, None), "{name:?}");
        }
        assert_eq!(
            (presets.beside("Sorcerer", true), presets.beside("Druid", false)),
            (Some("Druid"), Some("Sorcerer"))
        );
        for number in 0..60 {
            presets.add(Preset { name: number.to_string(), ..Preset::default() });
        }
        assert!(presets.len() == MOST && presets.is_full());
        let all: Vec<_> = presets.names().map(str::to_owned).collect();
        let gone = all.iter().filter(|name| presets.remove(name)).count();
        assert_eq!((gone, presets.len()), (MOST - 1, 1));
        assert!(presets.rename(&all[MOST - 1], "Only"));
    }

    #[test]
    fn going_back_leaves_the_buttons_that_are_seen() {
        let mut presets = Presets::open(None);
        let before = presets.all().to_vec();
        let mut druid = presets.get("Druid").unwrap().clone();
        druid.buttons.remove(&(1, 1));
        druid.keys.give(Does::Press(Slot::new(1, 2)), 0, None, true);
        presets.put(druid.clone());
        presets.remove("Knight");
        presets.add(Preset { name: "New".into(), ..Preset::default() });
        presets.restore(before.clone());
        assert_eq!(names(&presets), ["Druid", "Knight", "Monk", "Paladin", "Sorcerer"]);
        let now = presets.get("Druid").unwrap();
        assert_eq!((&now.buttons, &now.keys), (&druid.buttons, &before[0].keys));
    }
}
