// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The page of a creature: how many were killed, how strong it is, what hurts it, where it lives and what it leaves.

use kinetix_assets::Races;
use kinetix_protocol::{BeastKills, BeastLoot, BeastPage, BeastReach, BeastStrength};
use kinetix_ui::Value;

use super::bestiary::{self, DIFFICULTIES, LAST_STAGE, RARITIES};
use super::number;

const STARS: u8 = 5;
/// The places for what it leaves, in each line.
const IN_A_LINE: usize = 15;
const LOOT_RARITIES: [&str; 5] = ["common", "uncommon", "semi-rare", "rare", "very-rare"];
/// By the number that the server gives them, and in the order in which they are seen.
const ELEMENTS: [&str; 8] = ["physical", "fire", "earth", "energy", "ice", "holy", "death", "healing"];

pub fn shown(page: &BeastPage, races: &Races) -> Value {
    let race = races.find(page.line.race);
    let rank = page.line.rank;
    let named = |names: &[&'static str], place: Option<u8>| {
        let name = place.and_then(|place| names.get(usize::from(place)));
        Value::from(*name.unwrap_or(&"unknown"))
    };
    let lit = |count: u8, lit: u8| Value::List((0..count).map(|place| Value::Bool(place < lit)).collect());
    let rows = [
        ("number", number(page.line.race)),
        ("name", bestiary::name(race, page.line.race)),
        ("look", bestiary::look(race, false)),
        ("kills", kills(page.kills, page.line.stage >= LAST_STAGE)),
        ("difficulty", named(&DIFFICULTIES, rank.map(|rank| rank.difficulty))),
        ("stars", lit(STARS, rank.map_or(0, |rank| rank.difficulty))),
        ("rarity", named(&RARITIES, rank.map(|rank| rank.rarity))),
        ("diamonds", lit(RARITIES.len() as u8, rank.map_or(0, |rank| rank.rarity.saturating_add(1)))),
        ("strength", page.strength.as_ref().map_or(Value::Nil, strength)),
        ("elements", elements(&page.elements)),
        ("places", places(page)),
        ("loot", loot(&page.loot)),
    ];
    Value::map(rows.into_iter().chain(bestiary::marks(&page.line, page.masteries)))
}

/// The bar has a part for each stage, and only the next one is being filled.
pub fn kills(kills: BeastKills, is_done: bool) -> Value {
    let mut from = 0;
    let parts = kills.steps.map(|goal| {
        let goal = u32::from(goal);
        let (size, done) = (goal.saturating_sub(from).max(1), kills.done.saturating_sub(from));
        from = goal;
        let filled = if is_done { 100.0 } else { 100.0 * f64::from(done.min(size)) / f64::from(size) };
        Value::map([("filled", Value::Number(filled)), ("goal", goal.into())])
    });
    Value::map([("done", kills.done.into()), ("is-done", is_done.into()), ("parts", Value::List(parts.into()))])
}

fn strength(strength: &BeastStrength) -> Value {
    let mitigation = format!("{:.2}", strength.mitigation);
    let (whole, cents) = mitigation.split_once('.').unwrap_or((&mitigation, ""));
    let whole = Value::Number(whole.parse().unwrap_or_default());
    Value::map([
        ("charm-points", number(strength.charm_points)),
        (
            "attacks",
            match strength.attacks {
                BeastReach::Near => "near",
                BeastReach::Afar => "afar",
                BeastReach::Never => "never",
            }
            .into(),
        ),
        ("casts", strength.casts.into()),
        ("health", strength.health.into()),
        ("experience", strength.experience.into()),
        ("speed", number(strength.speed)),
        ("armor", number(strength.armor)),
        ("mitigation", Value::map([("whole", whole), ("cents", cents.into())])),
    ])
}

/// Every element is seen, even while nothing is known of it.
fn elements(known: &[(u8, i16)]) -> Value {
    let element = |(place, name): (usize, &&'static str)| {
        let percent = known.iter().find(|(element, _)| usize::from(*element) == place).map(|(_, percent)| *percent);
        let mut row = vec![("name", Value::from(*name))];
        if let Some(percent) = percent {
            let kind = match percent {
                ..0 => "heals",
                0 => "immune",
                1..100 => "strong",
                100 => "neutral",
                _ => "weak",
            };
            // ASSUMED(15.40): the marks of the bar are at a third, where nothing hurts it, and at two thirds, where it
            // is hurt as usual. How far it goes between them is not in the files of the official client.
            let filled = (100.0 + f64::from(percent)) / 3.0;
            let filled = filled.clamp(0.0, 100.0);
            row.extend([
                ("kind", kind.into()),
                ("percent", Value::Number(percent.into())),
                ("filled", Value::Number(filled)),
            ]);
        }
        Value::map(row)
    };
    Value::List(ELEMENTS.iter().enumerate().map(element).collect())
}

fn places(page: &BeastPage) -> Value {
    let named = page.places.iter().filter(|place| !place.trim().is_empty());
    named.map(String::as_str).collect::<Vec<_>>().join("\n").into()
}

/// The lines go to the end, also where there is nothing.
fn loot(all: &[BeastLoot]) -> Value {
    let group = |(rarity, name): (usize, &&'static str)| {
        let of_it: Vec<_> = all.iter().filter(|loot| usize::from(loot.rarity) == rarity).collect();
        if of_it.is_empty() {
            return None;
        }
        let places = of_it.len().next_multiple_of(IN_A_LINE);
        let slots = (0..places).map(|place| of_it.get(place).map_or_else(|| Value::map([]), |loot| slot(loot)));
        Some(Value::map([("rarity", (*name).into()), ("slots", Value::List(slots.collect()))]))
    };
    Value::List(LOOT_RARITIES.iter().enumerate().filter_map(group).collect())
}

fn slot(loot: &BeastLoot) -> Value {
    let is_known = loot.item > 0;
    Value::map([
        ("is-used", true.into()),
        ("is-event", loot.event.into()),
        ("name", if is_known { loot.name.as_str().into() } else { Value::Nil }),
        ("thing", if is_known { Value::map([("id", number(loot.item))]) } else { Value::Nil }),
        ("many", loot.many.into()),
    ])
}
