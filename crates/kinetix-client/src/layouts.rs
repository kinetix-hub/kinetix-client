// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The layout of each character: the bars, their panels and the height of the map. Each one has its own file, so that
//! two clients open at once do not write over each other.

use std::path::PathBuf;

use kinetix_ui::Value;
use toml::Value as Kind;

use crate::settings::{Kept, file_named};
use crate::stage::Stage;

/// What a layout is made of, by the name of each part in the files.
const PARTS: [&str; 15] = [
    "layout",
    "panels",
    "skills",
    "status-bar",
    "inventory",
    "button-bar",
    "containers",
    "battle",
    "spell-list",
    "analysers",
    "shop",
    "stash",
    "vips",
    LOOT,
    ACTIONS,
];
/// Which bars are seen, and which preset says what their buttons do. It is only copied when the player asks for it,
/// because each vocation begins with its own.
const ACTIONS: &str = "actions";
/// What is looted is of each character, so it is only copied when the player asks for it too.
const LOOT: &str = "loot";
const FOLDER: &str = "layouts";
const SAME: &str = "same-layout";
/// Characters that another one can copy.
const MOST: usize = 50;
/// Files looked at to find them.
const MOST_FILES: usize = 500;

#[derive(Default)]
pub struct Layouts {
    /// The last layout used, whoever had it. New characters start with it. Nowhere in tests and proofs.
    last: Option<Kept>,
    own: Option<Kept>,
    character: String,
    /// All the characters use the last one.
    same: bool,
}

impl Layouts {
    pub fn new(kept: Option<Kept>) -> Self {
        let same = kept.as_ref().and_then(|kept| kept.read(SAME)?.as_bool()).unwrap_or(false);
        Self { last: kept, same, ..Self::default() }
    }

    /// From here on, what is read and kept is of this character.
    pub fn enter(&mut self, character: &str, stage: &mut Stage) {
        self.character = character.to_owned();
        self.own = self.last.as_ref().zip(file_of(character)).and_then(|(last, file)| last.beside(&file));
        if !self.same {
            self.start();
        }
        let others = self.others();
        stage.change("layout.profiles.character", Value::Text(character.into()));
        stage.change("layout.profiles.same", Value::Bool(self.same));
        stage.change("layout.profiles.from", others.first().cloned().map_or(Value::Nil, Value::Text));
        // Without a list, the line of the options that copies is not there.
        let list = (!others.is_empty()).then(|| Value::List(others.into_iter().map(Value::Text).collect()));
        stage.change("layout.profiles.others", list.unwrap_or(Value::Nil));
    }

    pub fn leave(&mut self, stage: &mut Stage) {
        (self.own, self.character) = (None, String::new());
        stage.change("layout.profiles", Value::Nil);
    }

    /// Does what the player asked for in the options. Returns whether the layout has to be read again.
    pub fn update(&mut self, stage: &mut Stage) -> bool {
        if self.character.is_empty() {
            return false;
        }
        let same = stage.is_true("layout.profiles.same");
        let changed = same != self.same;
        if changed {
            self.same = same;
            if let Some(last) = &self.last {
                keep(last, SAME, same.then_some(Kind::Boolean(true)));
            }
            if !same {
                self.start();
            }
        }
        let from = stage.text("layout.profiles.copy");
        if from.is_empty() {
            return changed;
        }
        stage.change("layout.profiles.copy", Value::Nil);
        let other = self.last.as_ref().zip(file_of(&from)).and_then(|(last, file)| last.beside(&file));
        let Some(other) = other.filter(Kept::exists) else { return changed };
        PARTS.iter().for_each(|part| self.keep(part, other.read(part)));
        true
    }

    /// The one that these layouts are of. Empty when nobody is in the game.
    pub fn character(&self) -> &str {
        &self.character
    }

    /// What is kept for all the characters.
    pub fn shared(&self) -> Option<&Kept> {
        self.last.as_ref()
    }

    pub fn read(&self, part: &str) -> Option<Kind> {
        self.own.as_ref().filter(|_| !self.same).or(self.last.as_ref())?.read(part)
    }

    /// What this character reached, which no other one gets even when all of them have the same layout.
    pub fn read_own(&self, part: &str) -> Option<Kind> {
        self.own.as_ref()?.read(part)
    }

    pub fn keep_own(&self, part: &str, value: Option<Kind>) {
        if let Some(own) = &self.own {
            keep(own, part, value);
        }
    }

    pub fn keep(&self, part: &str, value: Option<Kind>) {
        if let Some(own) = self.own.as_ref().filter(|_| !self.same) {
            keep(own, part, value.clone());
        }
        if let Some(last) = &self.last {
            keep(last, part, value);
        }
    }

    /// Gives a character without a layout the last one.
    fn start(&self) {
        let Some((own, last)) = self.own.as_ref().zip(self.last.as_ref()).filter(|(own, _)| !own.exists()) else {
            return;
        };
        keep(own, "name", Some(self.character.clone().into()));
        PARTS.iter().filter(|part| ![ACTIONS, LOOT].contains(part)).for_each(|part| keep(own, part, last.read(part)));
    }

    /// The other characters that have a layout here, by name.
    fn others(&self) -> Vec<String> {
        let folder = self.last.as_ref().and_then(|last| last.folder());
        let files = folder.and_then(|folder| std::fs::read_dir(folder.join(FOLDER)).ok());
        let mut names = Vec::new();
        for file in files.into_iter().flatten().flatten().take(MOST_FILES) {
            let place = PathBuf::from(FOLDER).join(file.file_name());
            let kept = self.last.as_ref().and_then(|last| last.beside(&place));
            let name = kept.and_then(|kept| kept.read("name")?.as_str().map(str::to_owned));
            // The name has to be the one of this file, which anyone can change.
            if let Some(name) = name.filter(|name| *name != self.character && file_of(name) == Some(place)) {
                names.push(name);
            }
        }
        names.sort_by_key(|name| name.to_lowercase());
        names.truncate(MOST);
        names
    }
}

fn keep(kept: &Kept, part: &str, value: Option<Kind>) {
    if let Err(error) = kept.keep(part, value) {
        eprintln!("the layout could not be saved: {error:#}");
    }
}

/// The name comes from the server.
fn file_of(character: &str) -> Option<PathBuf> {
    file_named("character", character).map(|file| PathBuf::from(FOLDER).join(file))
}

#[cfg(test)]
mod tests;
