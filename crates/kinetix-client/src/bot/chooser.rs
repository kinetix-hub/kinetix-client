// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that lists the spells or the potions that a row can have.

use kinetix_assets::Appearances;
use kinetix_bot::{POTIONS as ALL, Use, fits, potion};
use kinetix_ui::Value;

use super::choices::{FRIEND, POTIONS, SUPPORT};
use super::sight::Sight;
use super::{CHOICES, shown};
use crate::stage::Stage;

pub const WINDOW: &str = "bot-choice";

#[derive(Default)]
pub struct Chooser {
    /// The row that something is chosen for.
    row: Option<String>,
}

impl Chooser {
    pub fn update(&mut self, sight: &Sight<'_>, files: &Appearances, stage: &mut Stage) {
        let wanted = stage.text(&format!("{WINDOW}.row"));
        if wanted.is_empty() {
            return;
        }
        if self.row.as_ref() != Some(&wanted) {
            let list = list(&wanted, sight, files, stage);
            stage.change(&format!("{WINDOW}.chosen"), stage.value(&format!("{CHOICES}.{wanted}.choice")));
            stage.change(&format!("{WINDOW}.entries"), if list.is_empty() { Value::Nil } else { Value::List(list) });
            stage.open_window(WINDOW);
            self.row = Some(wanted);
            return;
        }
        let picked = stage.number(&format!("{WINDOW}.picked")).map(|picked| picked as u16);
        if let Some(picked) = picked {
            choose(&wanted, picked, stage);
        }
        if picked.is_some() || !stage.interface.is_open(WINDOW) {
            stage.close(WINDOW);
            stage.change(WINDOW, Value::Nil);
            self.row = None;
        }
    }
}

fn choose(row: &str, picked: u16, stage: &mut Stage) {
    stage.change(&format!("{CHOICES}.{row}.choice"), u32::from(picked).into());
    // One that only gives the other would never do what the row asks.
    let watches = match potion(picked).map(|potion| (potion.gives_life, potion.gives_mana)) {
        Some((true, false)) => "life",
        Some((false, true)) => "mana",
        _ => return,
    };
    if POTIONS.contains(&row) {
        stage.change(&format!("{CHOICES}.{row}.watches"), watches.into());
    }
}

/// Only what this vocation can ever have, by level.
fn list(row: &str, sight: &Sight<'_>, files: &Appearances, stage: &Stage) -> Vec<Value> {
    let view = sight.view(&[], &super::choices::first());
    let level = |level: u32| ("level", level.into());
    let id = |id: u16| ("id", u32::from(id).into());
    let is_own = |vocations: &[_]| vocations.is_empty() || view.vocation.is_some_and(|own| vocations.contains(&own));
    if POTIONS.contains(&row) {
        let potions = ALL.iter().filter(|potion| is_own(potion.vocations));
        return potions
            .map(|potion| {
                let about = shown::potion(potion.id, &view, files, &stage.interface);
                Value::map([about, vec![id(potion.id), level(potion.level.into())]].concat())
            })
            .collect();
    }
    let wanted = match row {
        FRIEND => Use::Friend,
        SUPPORT => Use::Support,
        _ => Use::Own,
    };
    let mut spells: Vec<_> =
        sight.spells.iter().filter(|spell| fits(spell, wanted) && is_own(&spell.vocations)).collect();
    spells.sort_by_key(|spell| spell.level);
    spells
        .into_iter()
        .map(|spell| Value::map([shown::spell(spell), vec![id(spell.id), level(spell.level)]].concat()))
        .collect()
}
