// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character is under, in the order of the official client. The name of each one is the name of its image and
//! of its text.

use kinetix_state::State;

/// The bits that the server sends, and the ones that are not shown while another is on.
const MARKS: [(&str, u32); 24] = [
    ("anniversary", 30),
    ("poisoned", 0),
    ("burning", 1),
    ("electrified", 2),
    ("bleeding", 15),
    ("agony", 27),
    ("powerless", 28),
    ("rooted", 19),
    ("feared", 20),
    ("drunk", 3),
    ("magic-shield", 26),
    ("virtue", 29),
    ("slowed", 5),
    ("hasted", 6),
    ("fighting", FIGHTING),
    ("drowning", 8),
    ("freezing", 9),
    ("dazzled", 10),
    ("cursed", 11),
    ("strengthened", 12),
    ("zone-block", ZONE_BLOCK),
    ("protected", 14),
    ("resting", RESTING),
    ("hex-1", 16),
];
const FIGHTING: u32 = 7;
const ZONE_BLOCK: u32 = 13;
/// The shield of before, which has the same image.
const SHIELD_OF_BEFORE: u32 = 4;
/// Not a bit: the server tells it in another message.
const RESTING: u32 = 64;
const HEXES: [(&str, u32); 2] = [("hex-2", 17), ("hex-3", 18)];
/// Only the strongest is shown.
const GOSHNAR: [(&str, u32); 5] =
    [("goshnar-5", 25), ("goshnar-4", 24), ("goshnar-3", 23), ("goshnar-2", 22), ("goshnar-1", 21)];
const BAKRAGORE: [&str; 9] = [
    "bakragore-1",
    "bakragore-2",
    "bakragore-3",
    "bakragore-4",
    "bakragore-5",
    "bakragore-6",
    "bakragore-7",
    "bakragore-8",
    "bakragore-9",
];
const SKULLS: [&str; 6] = ["skull-yellow", "skull-green", "skull-white", "skull-red", "skull-black", "skull-orange"];
/// The mark of who is on the same side of a war.
const ALLY: u8 = 1;

/// Whether the character is under one of them, by its name.
pub fn is_under(state: &State, name: &str) -> bool {
    let bit = MARKS.iter().find(|(known, _)| *known == name).map(|(_, bit)| *bit);
    bit.and_then(|bit| state.conditions().marks.checked_shr(bit)).is_some_and(|marks| marks & 1 == 1)
}

pub fn names(state: &State) -> Vec<&'static str> {
    let conditions = state.conditions();
    let has = |bit: u32| conditions.marks.checked_shr(bit).is_some_and(|marks| marks & 1 == 1);
    let is_on = |&(_, bit): &(&str, u32)| match bit {
        RESTING => conditions.rests,
        // The other one says the same and more.
        FIGHTING => has(FIGHTING) && !has(ZONE_BLOCK),
        26 => has(26) || has(SHIELD_OF_BEFORE),
        _ => has(bit),
    };
    let name = |(name, _): (&'static str, u32)| name;
    let numbered = |names: &[&'static str], number: u8| {
        usize::from(number).checked_sub(1).and_then(|place| names.get(place).copied())
    };
    let own = state.greeting().and_then(|greeting| state.creatures().get(greeting.player));
    let player = state.player();
    let mut names: Vec<_> = MARKS.into_iter().chain(HEXES).filter(is_on).map(name).collect();
    names.extend(GOSHNAR.into_iter().find(is_on).map(name));
    names.extend(numbered(&BAKRAGORE, conditions.taint));
    names.extend(own.and_then(|own| numbered(&SKULLS, own.skull)));
    names.extend(own.is_some_and(|own| own.emblem == ALLY).then_some("guild-war"));
    // Before the server tells about the player, its food is only not known.
    names.extend((player.most_health > 0 && player.food == 0).then_some("hungry"));
    names
}

#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static str> {
    let marks = MARKS.into_iter().chain(HEXES).chain(GOSHNAR).map(|(name, _)| name);
    marks.chain(BAKRAGORE).chain(SKULLS).chain(["guild-war", "hungry"])
}
