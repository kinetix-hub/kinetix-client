// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A player who is looked at closely: what it wears, and what is told of it or of one of its things.

use kinetix_assets::Appearances;
use kinetix_protocol::{Outfit, Worn};
use kinetix_ui::Value;

use super::{about, lines, text_of};
use crate::inventory::name_of_slot;
use crate::stage::Stage;

pub struct Person {
    worn: Worn,
    /// The place of the thing that is told of, or the player itself.
    chosen: Option<u8>,
    /// The outfit takes the place of the things.
    shows_outfit: bool,
}

impl Person {
    pub fn new(worn: &Worn) -> Self {
        Self { worn: worn.clone(), chosen: None, shows_outfit: false }
    }

    /// Takes what was pressed, which the interface writes at this path. With `lets_go`, pressing the thing that is
    /// chosen goes back to the player. Returns whether anything changed.
    pub fn choose(&mut self, path: &str, lets_go: bool, stage: &mut Stage) -> bool {
        let (slot, turn) = (format!("{path}.slot"), format!("{path}.turn"));
        if stage.is_true(&turn) {
            stage.change(&turn, Value::Nil);
            (self.shows_outfit, self.chosen) = (!self.shows_outfit, None);
            return true;
        }
        let name = stage.text(&slot);
        if name.is_empty() {
            return false;
        }
        stage.change(&slot, Value::Nil);
        let pressed = self.worn.things.iter().map(|worn| worn.slot).find(|slot| name_of_slot(*slot) == name);
        let Some(pressed) = pressed else { return false };
        let is_again = self.chosen == Some(pressed);
        self.chosen = (!(is_again && lets_go)).then_some(pressed);
        true
    }

    pub fn shown(&self, files: &Appearances) -> Value {
        let slots = self.worn.things.iter().filter_map(|worn| {
            let parts = about(&worn.thing, files);
            let picture = parts.into_iter().find(|(name, _)| *name == "picture")?.1;
            Some((name_of_slot(worn.slot), picture))
        });
        let mut shown = vec![
            ("player", self.worn.name.as_str().into()),
            ("look", look(&self.worn.outfit)),
            ("slots", Value::map(slots)),
            ("shows-outfit", self.shows_outfit.into()),
            ("chosen", self.chosen.map_or("", name_of_slot).into()),
        ];
        match self.thing() {
            Some(thing) => shown.extend(about(thing, files).into_iter().filter(|(name, _)| *name != "picture")),
            None => shown.extend([
                ("name", self.worn.name.as_str().into()),
                ("text", lines(&self.worn.about).into()),
                ("imbuements", Value::List(Vec::new())),
            ]),
        }
        Value::map(shown)
    }

    /// What is told now, for other programs.
    pub fn text(&self) -> String {
        let own = || format!("{}\n{}", self.worn.name, lines(&self.worn.about));
        self.thing().map_or_else(own, text_of)
    }

    fn thing(&self) -> Option<&kinetix_protocol::Seen> {
        let chosen = self.chosen?;
        self.worn.things.iter().find(|worn| worn.slot == chosen).map(|worn| &worn.thing)
    }
}

/// Someone for an `item` of the interface. Nothing when it is not seen.
pub fn look(outfit: &Outfit) -> Value {
    if outfit.look == 0 {
        return if outfit.item == 0 { Value::Nil } else { Value::map([("id", u32::from(outfit.item).into())]) };
    }
    Value::map([
        ("outfit", u32::from(outfit.look).into()),
        ("colors", Value::List(outfit.colors.map(|color| u32::from(color).into()).into())),
        ("addons", u32::from(outfit.addons).into()),
    ])
}
