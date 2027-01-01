// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where one of two mods is chosen, after the place of a gem was drawn again.

use kinetix_ui::Value;

use super::mods;
use super::told::Mod;
use super::view::View;
use super::words::Words;
use crate::stage::Stage;

pub const WINDOW: &str = "wheel-reshape";

/// A place of a gem that waits for the choice of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawn {
    pub gem: u16,
    pub place: u8,
}

impl Drawn {
    /// What the window shows. `None` when that gem is gone.
    pub fn told(self, drawn: [u8; 3], words: &Words, view: &View) -> Option<Value> {
        let place = usize::from(self.place);
        let gem = mods::own_gem(&view.wheel, self.gem)?;
        let (own, new) = (gem.mods().nth(place)?, drawn.get(place).copied()?);
        let told = |number: u8| {
            let of = Mod::at(place, number);
            let grade = mods::grade(&view.wheel, number, of.is_supreme);
            let text = words.mod_about(of, grade);
            Value::map([("picture", of.picture(grade, String::new(), true)), ("text", text.into())])
        };
        Some(Value::map([("current", told(own)), ("new", told(new))]))
    }

    pub fn open(told: Value, stage: &mut Stage) {
        stage.change(WINDOW, told);
        stage.open_window(WINDOW);
    }
}
