// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the perks of a weapon can be changed for, and the picture of each one.

use kinetix_assets::Perk;

pub const MOST_RANK: u8 = 10;

/// The kinds of perks with something of their own here.
pub mod kind {
    pub const SKILL: u8 = 3;
    pub const MAGIC: u8 = 4;
    pub const SPELL: u8 = 5;
    pub const CLASS: u8 = 6;
    pub const ELEMENT_CHANCE: u8 = 9;
    pub const ELEMENT_DAMAGE: u8 = 13;
    pub const AT_RANGE: u8 = 22;
    pub const OF_SKILL_TO_ATTACK: u8 = 25;
    pub const OF_SKILL_TO_SPELLS: u8 = 26;
    pub const OF_SKILL_TO_HEALING: u8 = 27;
    pub const PIERCE: u8 = 31;
    pub const MISSILE: u8 = 32;
    pub const OF_BEST_TO_ATTACK: u8 = 33;
}

/// What changes in a spell.
pub mod augment {
    pub const DAMAGE: u8 = 2;
    pub const HEALING: u8 = 3;
    pub const CHAIN: u8 = 5;
    pub const COOLDOWN: u8 = 6;
    pub const LIFE_LEECH: u8 = 14;
    pub const MANA_LEECH: u8 = 15;
    pub const CRITICAL_DAMAGE: u8 = 16;
    pub const CRITICAL_CHANCE: u8 = 17;
}

/// Options about spells come first: some spells of each vocation, and for each one what changes in it.
const SPELLS: [[u16; 6]; 5] = [
    [80, 105, 106, 59, 316, 261],
    [124, 302, 303, 258, 57, 122],
    [13, 24, 240, 260, 310, 23],
    [43, 120, 263, 262, 317, 318],
    [289, 288, 294, 287, 301, 290],
];
/// What changes, and how much of it there is with the worst and with the best rank.
const AUGMENTS: [(u8, f32, f32); 5] = [
    (augment::CRITICAL_CHANCE, 0.01, 0.03),
    (augment::CRITICAL_DAMAGE, 0.05, 0.2),
    (augment::DAMAGE, 0.01, 0.03),
    (augment::MANA_LEECH, 0.01, 0.06),
    (augment::LIFE_LEECH, 0.01, 0.12),
];
/// Places for the spells of each one of them, of which not all are used.
const SPELL_PLACES: u16 = 10;
const LAST_OF_SPELLS: u16 = 250;
/// Its damage gets better than the one of the others.
const FLURRY: u16 = 289;
const FLURRY_DAMAGE: f32 = 0.05;
const CLASSES: u16 = 21;
const OF_CLASS: (f32, f32) = (0.005, 0.025);
/// The others: the number of the option, the kind of the perk, and what it gives with the worst and the best rank.
const OTHERS: [(u16, u8, f32, f32); 13] = [
    (281, 10, 0.005, 0.015),
    (282, 11, 0.005, 0.025),
    (283, 14, 0.02, 0.15),
    (284, 15, 0.03, 0.2),
    (285, 19, 2.0, 12.0),
    (286, 20, 4.0, 24.0),
    (287, 21, 10.0, 50.0),
    (291, kind::OF_BEST_TO_ATTACK, 0.02, 0.1),
    (292, kind::OF_SKILL_TO_SPELLS, 0.01, 0.08),
    (293, kind::OF_SKILL_TO_HEALING, 0.02, 0.1),
    (321, 28, 0.02, 0.1),
    (322, 29, 0.005, 0.025),
    (323, 30, 0.04, 0.1),
];

/// What an option gives with a rank. `None` when its number means nothing.
// ASSUMED(15.40): each rank gives as much more as the others, as only the first and the last were seen.
pub fn option(number: u16, rank: u8) -> Option<Perk> {
    let (perk, first, last) = ends(number)?;
    let rank = f32::from(rank.min(MOST_RANK)) / f32::from(MOST_RANK);
    Some(Perk { value: first + (last - first) * rank, ..perk })
}

fn ends(number: u16) -> Option<(Perk, f32, f32)> {
    if (1..=LAST_OF_SPELLS).contains(&number) {
        let at = usize::from(number - 1);
        let (group, place) = (at / usize::from(SPELL_PLACES), at % usize::from(SPELL_PLACES));
        let spell = *SPELLS.get(group / AUGMENTS.len())?.get(place)?;
        let &(augment, first, last) = AUGMENTS.get(group % AUGMENTS.len())?;
        let last = if (spell, augment) == (FLURRY, augment::DAMAGE) { FLURRY_DAMAGE } else { last };
        return Some((Perk { kind: kind::SPELL, of: spell.into(), augment, ..Perk::default() }, first, last));
    }
    if let Some(class) = number.checked_sub(LAST_OF_SPELLS).filter(|class| *class <= CLASSES) {
        return Some((Perk { kind: kind::CLASS, of: class.into(), ..Perk::default() }, OF_CLASS.0, OF_CLASS.1));
    }
    let &(_, kind, first, last) = OTHERS.iter().find(|(known, ..)| *known == number)?;
    Some((Perk { kind, ..Perk::default() }, first, last))
}

/// Every option there is.
pub fn options() -> impl Iterator<Item = u16> {
    (1..=OTHERS.last().map_or(0, |(number, ..)| *number)).filter(|number| ends(*number).is_some())
}

/// Where a picture is: the name of a sheet and the place in it.
pub type Picture = (&'static str, u32);

/// The kinds of damage by their numbers, in the order of the sheets about them.
const ELEMENTS: [(&[u32], &str); 7] = [
    (&[0, 1, 4], "physical"),
    (&[8], "fire"),
    (&[32], "energy"),
    (&[16], "earth"),
    (&[64], "ice"),
    (&[256], "death"),
    (&[128], "holy"),
];
const MAGIC: [&str; 7] = ["fire", "ice", "earth", "energy", "death", "holy", "healing"];
const SKILLS: [(u32, &str); 8] = [
    (8, "sword"),
    (10, "axe"),
    (9, "club"),
    (11, "fist"),
    (1, "magic"),
    (6, "shielding"),
    (7, "distance"),
    (13, "fishing"),
];
/// The one of the best skill is after those of each skill.
const BEST: u32 = SKILLS.len() as u32;
/// The classes in the sheet are by name, but the last ones are at the end.
const CLASS_PICTURES: [u32; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];

fn place_in<T>(all: &[T], is: impl Fn(&T) -> bool) -> u32 {
    all.iter().position(is).unwrap_or_default() as u32
}

pub fn element(number: u32) -> &'static str {
    const HEALING: [u32; 2] = [512, 1 << 20];
    let found = ELEMENTS.iter().find(|(numbers, _)| numbers.contains(&number));
    found.map_or(if HEALING.contains(&number) { "healing" } else { "physical" }, |(_, name)| name)
}

/// `None` when the perk is about the best of them.
pub fn skill(number: u32) -> Option<&'static str> {
    SKILLS.iter().find(|(known, _)| *known == number).map(|(_, name)| *name)
}

/// The place of a skill in the sheets about them.
fn skill_place(number: u32) -> u32 {
    SKILLS.iter().position(|(known, _)| *known == number).map_or(BEST, |place| place as u32)
}

/// The picture of a perk, except for what is about a spell, which has the one of the spell.
pub fn picture(perk: &Perk) -> Option<Picture> {
    let element_place = || place_in(&ELEMENTS, |(_, name)| *name == element(perk.of));
    Some(match perk.kind {
        0..=2 => ("plain", perk.kind.into()),
        kind::SKILL => ("skill", skill_place(perk.of)),
        kind::MAGIC => ("magic", place_in(&MAGIC, |name| *name == element(perk.of))),
        kind::CLASS => {
            let class = (perk.of as usize).checked_sub(1)?;
            ("class", *CLASS_PICTURES.get(class)?)
        }
        kind::ELEMENT_CHANCE => ("element-chance", element_place()),
        kind::ELEMENT_DAMAGE => ("element-damage", element_place()),
        kind::OF_SKILL_TO_ATTACK | kind::OF_BEST_TO_ATTACK => ("attack", skill_place(perk.of)),
        kind::OF_SKILL_TO_SPELLS => ("spells", skill_place(perk.of)),
        kind::OF_SKILL_TO_HEALING => ("healing", skill_place(perk.of)),
        kind::PIERCE => ("pierce", element_place()),
        kind::MISSILE => ("missile", element_place()),
        _ => ("plain", plain_place(perk.kind)?),
    })
}

/// The place of the other kinds in the sheet of what has no sheet of its own.
fn plain_place(kind: u8) -> Option<u32> {
    const ORDER: [u8; 22] = [0, 1, 2, 7, 8, 10, 11, 12, 14, 15, 17, 16, 19, 18, 21, 20, 22, 23, 24, 28, 29, 30];
    ORDER.iter().position(|own| *own == kind).map(|place| place as u32)
}

/// The place of the small picture of what changes in a spell.
pub fn augment_place(augment: u8) -> Option<u32> {
    Some(match augment {
        augment::DAMAGE | augment::HEALING => 6,
        augment::CHAIN => 10,
        augment::COOLDOWN => 5,
        augment::LIFE_LEECH => 11,
        augment::MANA_LEECH => 12,
        augment::CRITICAL_DAMAGE | augment::CRITICAL_CHANCE => 7,
        _ => return None,
    })
}
