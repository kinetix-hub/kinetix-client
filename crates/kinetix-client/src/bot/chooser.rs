// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that lists the spells, the potions or the runes that a row can have, and the order of the attacks.

use kinetix_assets::Vocation;
use kinetix_bot::{POTIONS as ALL, Use, View, fits, is_attack, is_stance, potion, trains, weapons};
use kinetix_ui::Value;

use super::business::MONEY;
use super::choices::combat::{ATTACKS, STANCE};
use super::choices::healing::{FRIEND, POTIONS, SUPPORT};
use super::choices::routine::{EXERCISE, TRAINING};
use super::choices::supplies::SUPPLIES;
use super::hands::ByHand;
use super::sight::{Crowd, Sight};
use super::{PLACES, shown};
use crate::stage::Stage;

pub const WINDOW: &str = "bot-choice";

#[derive(Default)]
pub struct Chooser {
    /// The row that something is chosen for.
    row: Option<String>,
}

impl Chooser {
    pub fn update(&mut self, sight: &Sight<'_>, stage: &mut Stage) {
        raise(stage);
        let wanted = stage.text(&format!("{WINDOW}.row"));
        if wanted.is_empty() {
            return;
        }
        if self.row.as_ref() != Some(&wanted) {
            let list = list(&wanted, sight, stage);
            stage.change(&format!("{WINDOW}.chosen"), stage.value(&format!("{PLACES}.{wanted}.choice")));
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

/// An attack changes places with the one before it.
fn raise(stage: &mut Stage) {
    let path = format!("{WINDOW}.raised");
    let raised = stage.text(&path);
    if raised.is_empty() {
        return;
    }
    stage.change(&path, Value::Nil);
    for (before, own) in ATTACKS.iter().zip(ATTACKS.iter().skip(1)).filter(|(_, own)| **own == raised) {
        let [before, own] = [before, own].map(|row| format!("{PLACES}.{row}"));
        let (up, down) = (stage.value(&own), stage.value(&before));
        stage.change(&before, up);
        stage.change(&own, down);
    }
}

fn choose(row: &str, picked: u16, stage: &mut Stage) {
    stage.change(&format!("{PLACES}.{row}.choice"), u32::from(picked).into());
    // One that only gives the other would never do what the row asks.
    let watches = match potion(picked).map(|potion| (potion.gives_life, potion.gives_mana)) {
        Some((true, false)) => "life",
        Some((false, true)) => "mana",
        _ => return,
    };
    if POTIONS.contains(&row) {
        stage.change(&format!("{PLACES}.{row}.watches"), watches.into());
    }
}

/// Only what this vocation can ever have, by level.
fn list(row: &str, sight: &Sight<'_>, stage: &Stage) -> Vec<Value> {
    let crowd = Crowd::default();
    let view: View<'_> = sight.view(&crowd, &ByHand::default());
    let level = |level: u32| ("level", level.into());
    let id = |id: u16| ("id", u32::from(id).into());
    let is_own =
        |vocations: &[Vocation]| vocations.is_empty() || view.vocation.is_some_and(|own| vocations.contains(&own));
    if row == EXERCISE {
        let entry = |weapon| [shown::thing(weapon, &view, sight.files, &stage.interface), vec![id(weapon), level(0)]];
        // The ones that the character has come first.
        let mut all: Vec<_> = weapons().collect();
        all.sort_by_key(|weapon| view.game.amount(*weapon) == 0);
        return all.into_iter().map(|weapon| Value::map(entry(weapon).concat())).collect();
    }
    let is_supply = SUPPLIES.contains(&row);
    if is_supply || POTIONS.contains(&row) {
        let potions = ALL.iter().filter(|potion| is_own(potion.vocations));
        let mut things: Vec<_> = potions.map(|potion| (potion.id, u32::from(potion.level))).collect();
        if is_supply {
            let runes = sight.spells.iter().filter_map(|spell| spell.rune.as_ref());
            let mut runes: Vec<_> = runes.filter(|rune| is_own(&rune.vocations)).map(|rune| rune.id).collect();
            // Anything else, as ammunition, is chosen by who has one.
            let others = sight.state.belongings().map(|(id, ..)| id);
            runes.extend(others.filter(|id| !MONEY.contains(id) && sight.files.trade(*id).market.is_some()));
            for id in runes {
                if things.iter().all(|(other, _)| *other != id) {
                    things.push((id, 0));
                }
            }
        }
        let entry = |(thing, least): (u16, u32)| {
            let about = shown::thing(thing, &view, sight.files, &stage.interface);
            Value::map([about, vec![id(thing), level(least)]].concat())
        };
        return things.into_iter().map(entry).collect();
    }
    let mut spells: Vec<_> = sight.spells.iter().collect();
    spells.retain(|spell| {
        let does = match row {
            FRIEND => fits(spell, Use::Friend),
            SUPPORT => fits(spell, Use::Support),
            STANCE => is_stance(spell),
            TRAINING => trains(spell),
            row if ATTACKS.contains(&row) => is_attack(spell),
            _ => fits(spell, Use::Own),
        };
        does && is_own(spell.rune.as_ref().map_or(&spell.vocations, |rune| &rune.vocations))
    });
    // The spells first, and then the runes.
    spells.sort_by_key(|spell| (spell.rune.is_some(), spell.level));
    let entry = |spell| {
        let about = shown::attack(spell, &view, sight.files, &stage.interface);
        Value::map([about, vec![id(spell.id), level(spell.level)]].concat())
    };
    spells.into_iter().map(entry).collect()
}
