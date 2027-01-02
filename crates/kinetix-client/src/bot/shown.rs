// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the windows say of each thing that the bot can do: which spell or potion it is, and why it is not done.

use kinetix_assets::{Appearances, Spell};
use kinetix_bot::{Obstacle, Reach, Use, View, hits_many};
use kinetix_ui::{Interface, Value};

use super::choices::Choices;
use super::choices::combat::{ATTACKS, PREFERS, STANCE};
use super::choices::healing::{FRIEND, POTIONS, SPELLS, SUPPORT};
use super::choices::hunt::MONSTERS;
use super::choices::routine::{EXERCISE, TRAINING};
use super::choices::supplies::SUPPLIES;

/// What the lists of the window have, by the names of their texts.
const LISTS: [(&str, &[&str]); 5] = [
    ("pages", &["healing", "combat", "hunt", "supplies", "routine"]),
    ("watches", &["life", "mana"]),
    ("who", &["party", "names"]),
    ("when", &["life", "monsters"]),
    ("monsters", &MONSTERS),
];

/// The name of a thing, which the files have in small letters.
pub fn name_of(thing: u16, files: &Appearances) -> String {
    let mut letters = files.name(thing).chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

pub fn spell(spell: &Spell) -> Vec<(&'static str, Value)> {
    let icon = spell.icon.map_or(Value::Nil, |icon| u32::from(icon).into());
    vec![("icon", icon), ("name", spell.name.as_str().into()), ("about", spell.words.as_str().into())]
}

/// With how many the character has.
pub fn thing(id: u16, view: &View<'_>, files: &Appearances, interface: &Interface) -> Vec<(&'static str, Value)> {
    let amount = view.game.amount(id);
    let about = interface.translate("bot.carried", &[("count", amount.into())]);
    let thing = Value::map([("id", u32::from(id).into()), ("amount", 1_u32.into())]);
    vec![("thing", thing), ("name", name_of(id, files).into()), ("about", about.into())]
}

/// A spell, or the rune that it makes.
pub fn attack(of: &Spell, view: &View<'_>, files: &Appearances, interface: &Interface) -> Vec<(&'static str, Value)> {
    let mut row = of.rune.as_ref().map_or_else(|| spell(of), |rune| thing(rune.id, view, files, interface));
    row.push(("many", hits_many(of).into()));
    row
}

pub fn data(
    Choices { healing, combat, hunt, routine, .. }: &Choices,
    (has_route, has_place): (bool, bool),
    (view, reach): (&View<'_>, &Reach<'_>),
    files: &Appearances,
    interface: &Interface,
) -> Value {
    let of_spell = |id: Option<u16>| id.and_then(|id| view.game.spell(id)).map(spell).unwrap_or_default();
    let mut rows = Vec::new();
    for (name, row) in SPELLS.into_iter().zip(&healing.spells) {
        rows.push((name, of_spell(row.spell), row.obstacle(Use::Own, view)));
    }
    for (name, row) in POTIONS.into_iter().zip(&healing.potions) {
        let about = row.potion.map(|id| thing(id, view, files, interface)).unwrap_or_default();
        rows.push((name, about, row.obstacle(view)));
    }
    rows.push((FRIEND, of_spell(healing.friends.row.spell), healing.friends_obstacle(view)));
    rows.push(("shield", Vec::new(), healing.shield_obstacle(view)));
    rows.push((SUPPORT, of_spell(healing.support.row.spell), healing.support_obstacle(view)));
    rows.push(("haste", Vec::new(), healing.haste_obstacle(view)));
    for (name, row) in ATTACKS.into_iter().zip(&combat.rows) {
        let of = row.spell.and_then(|id| view.game.spell(id));
        let about = of.map(|of| attack(of, view, files, interface)).unwrap_or_default();
        rows.push((name, about, row.obstacle(view)));
    }
    rows.push((STANCE, of_spell(combat.stance.spell), combat.stance_obstacle(view)));
    for (name, row) in SUPPLIES.into_iter().zip(&hunt.supplies.rows) {
        rows.push((name, row.item.map(|id| thing(id, view, files, interface)).unwrap_or_default(), None));
    }
    let obstacle = match hunt {
        hunt if !hunt.is_on => None,
        _ if !has_route => Some(Obstacle::NoRoute),
        hunt => (hunt.fights && !combat.targets).then_some(Obstacle::NoTargets),
    };
    rows.push(("hunt", Vec::new(), obstacle));
    let is_lost = hunt.is_on && hunt.loots && !has_place;
    rows.push(("loot", Vec::new(), is_lost.then_some(Obstacle::NoPlace)));
    let weapon = routine.exercise.weapon.map(|id| thing(id, view, files, interface)).unwrap_or_default();
    rows.push((EXERCISE, weapon, routine.exercise_obstacle(view, reach)));
    rows.push((TRAINING, of_spell(routine.training.spell), routine.training_obstacle(view)));
    rows.push(("food", Vec::new(), routine.food_obstacle(view)));
    let [knife, stake] = routine.tool_obstacles(view);
    rows.extend([("skin", Vec::new(), knife), ("stake", Vec::new(), stake)]);
    let problems = rows.iter().filter_map(|(name, _, obstacle)| {
        // What goes away by itself would come and go all the time.
        let obstacle = obstacle.filter(|obstacle| !obstacle.is_passing())?;
        let name = interface.translate(&format!("bot.rows.{name}"), &[]);
        let why = interface.translate(&format!("bot.obstacles.{}", obstacle.name()), &[]);
        Some(Value::from(format!("{name}: {why}")))
    });
    let problems: Vec<_> = problems.collect();
    let problems = if problems.is_empty() { Value::Nil } else { Value::List(problems) };
    let row = |(name, mut row, obstacle): (&'static str, Vec<(&'static str, Value)>, Option<Obstacle>)| {
        // Its line is the one of what it is about.
        if obstacle.is_some() {
            row.retain(|(name, _)| *name != "about");
        }
        row.push(("obstacle", obstacle.map_or(Value::Nil, |obstacle| obstacle.name().into())));
        (name, Value::map(row))
    };
    let rows = Value::map(rows.into_iter().map(row));
    let list = |items: Vec<&str>| Value::List(items.into_iter().map(Value::from).collect());
    let mut lists: Vec<_> = LISTS.into_iter().map(|(name, items)| (name, list(items.to_vec()))).collect();
    lists.push(("prefers", list(PREFERS.map(|(name, _)| name).to_vec())));
    Value::map([("rows", rows), ("lists", Value::map(lists)), ("problems", problems)])
}
