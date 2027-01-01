// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the mods of the gems do, with the numbers of the official client.

use kinetix_protocol::{Wheel, WheelGem};

use super::board::Domain;
use super::perks::{self, Gain};

/// How many gems fit in the vessels, and the quality that each vessel takes.
pub const QUALITIES: [u8; 8] = [0, 1, 2, 0, 2, 1, 2, 2];
/// The place of a gem whose mods are supreme.
pub const SUPREME: usize = 2;

/// The elements, by the keys of their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Element {
    Physical,
    Fire,
    Earth,
    Energy,
    Ice,
    Holy,
    Death,
    LifeDrain,
    ManaDrain,
}

impl Element {
    pub fn key(self) -> &'static str {
        match self {
            Self::Physical => "physical",
            Self::Fire => "fire",
            Self::Earth => "earth",
            Self::Energy => "energy",
            Self::Ice => "ice",
            Self::Holy => "holy",
            Self::Death => "death",
            Self::LifeDrain => "life-drain",
            Self::ManaDrain => "mana-drain",
        }
    }
}

/// What a mod gives, already of its grade. Shares are in percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    Resistance(Element, f64),
    Health(f64),
    Mana(f64),
    Capacity(f64),
    Mitigation(f64),
    Dodge(f64),
    CriticalDamage(f64),
    LifeLeech(f64),
    ManaLeech(f64),
    /// Points for the large perk of a domain.
    Mastery(Domain, u32),
    Spell(u16, Gain),
    /// Another chance of momentum, which comes with less cooldown.
    Momentum(f64),
}

/// How much better each grade makes a mod.
fn grown(value: f64, grade: u8) -> f64 {
    value
        * match grade {
            0 => 1.0,
            1 => 1.1,
            2 => 1.2,
            _ => 1.5,
        }
}

/// The value of this grade, from a list with one for each.
fn graded(values: [f64; 4], grade: u8) -> f64 {
    values.get(usize::from(grade)).copied().unwrap_or_default()
}

/// What a basic mod does to a vocation. Empty when there is no such mod.
pub fn basic(number: u8, grade: u8, vocation: u8) -> Vec<Effect> {
    use Element::{Death, Earth, Energy, Fire, Holy, Ice, LifeDrain, ManaDrain, Physical};
    // What takes away does not grow.
    let resist = |element, share: f64| {
        let share = if share > 0.0 { grown(share, grade) } else { share };
        Effect::Resistance(element, share)
    };
    let [health, mana, capacity] =
        perks::each_point(vocation).map(|each| move |of: f64| grown(f64::from(each) * of, grade));
    let (whole, half) = (100.0, 50.0);
    let trade = |one, other| vec![resist(one, 3.0), resist(other, -2.0)];
    let pair = |one, other| vec![resist(one, 1.0), resist(other, 1.0)];
    let with = |effect, element| vec![effect, resist(element, 1.0)];
    match number {
        0 => vec![resist(Physical, 1.0)],
        1 => vec![resist(Holy, 1.0)],
        2 => vec![resist(Death, 1.0)],
        3 => vec![resist(Fire, 2.0)],
        4 => vec![resist(Earth, 2.0)],
        5 => vec![resist(Ice, 2.0)],
        6 => vec![resist(Energy, 2.0)],
        7 => vec![resist(Holy, 1.5), resist(Death, -1.0)],
        8 => vec![resist(Death, 1.5), resist(Holy, -1.0)],
        9 => pair(Fire, Earth),
        10 => pair(Fire, Ice),
        11 => pair(Fire, Energy),
        12 => pair(Earth, Ice),
        13 => pair(Earth, Energy),
        14 => pair(Ice, Energy),
        15 => trade(Fire, Earth),
        16 => trade(Fire, Ice),
        17 => trade(Fire, Energy),
        18 => trade(Earth, Fire),
        19 => trade(Earth, Ice),
        20 => trade(Earth, Energy),
        21 => trade(Ice, Earth),
        22 => trade(Ice, Fire),
        23 => trade(Ice, Energy),
        24 => trade(Energy, Earth),
        25 => trade(Energy, Ice),
        26 => trade(Energy, Fire),
        27 => vec![resist(ManaDrain, 3.0)],
        28 => vec![resist(LifeDrain, 3.0)],
        29 => vec![resist(ManaDrain, 1.5), resist(LifeDrain, 1.5)],
        30 => vec![Effect::Mitigation(grown(20.0, grade))],
        31 => vec![Effect::Health(health(whole))],
        33 => with(Effect::Mana(mana(half)), Fire),
        34 => with(Effect::Mana(mana(half)), Energy),
        35 => with(Effect::Mana(mana(half)), Earth),
        36 => with(Effect::Mana(mana(half)), Ice),
        37 => vec![Effect::Mana(mana(whole))],
        38 => with(Effect::Health(health(half)), Fire),
        39 => with(Effect::Health(health(half)), Energy),
        40 => with(Effect::Health(health(half)), Earth),
        41 => with(Effect::Health(health(half)), Ice),
        44 => with(Effect::Capacity(capacity(half)), Fire),
        45 => with(Effect::Capacity(capacity(half)), Energy),
        46 => with(Effect::Capacity(capacity(half)), Earth),
        47 => with(Effect::Capacity(capacity(half)), Ice),
        48 => vec![Effect::Capacity(capacity(whole))],
        _ => Vec::new(),
    }
}

/// The spells that are better with a supreme mod: its number, the spell and what it gives in the first grade.
const SPELLS: [(u8, u16, Gain); 91] = {
    use Gain::{Cooldown, CriticalDamage, Damage, Healing};
    [
        (4, 3, Healing(5.0)),
        (6, 264, Cooldown(-900.0)),
        (7, 261, Cooldown(-2.0)),
        (8, 261, Damage(6.0)),
        (9, 261, CriticalDamage(12.0)),
        (10, 105, Damage(5.0)),
        (11, 105, CriticalDamage(10.0)),
        (12, 80, Damage(5.0)),
        (13, 80, CriticalDamage(12.0)),
        (14, 59, Damage(7.0)),
        (15, 59, CriticalDamage(14.0)),
        (16, 106, Damage(8.0)),
        (17, 106, CriticalDamage(16.0)),
        (18, 62, Damage(12.0)),
        (19, 62, CriticalDamage(24.0)),
        (20, 239, Healing(10.0)),
        (24, 265, Cooldown(-900.0)),
        (26, 258, Damage(6.0)),
        (27, 258, CriticalDamage(12.0)),
        (28, 124, Damage(5.0)),
        (29, 124, CriticalDamage(10.0)),
        (30, 122, Damage(8.0)),
        (31, 122, CriticalDamage(16.0)),
        (32, 111, Damage(10.0)),
        (33, 111, CriticalDamage(20.0)),
        (34, 57, Damage(8.0)),
        (35, 57, CriticalDamage(12.0)),
        (36, 268, Cooldown(-6.0)),
        (37, 258, Cooldown(-2.0)),
        (38, 36, Healing(6.0)),
        (42, 266, Cooldown(-900.0)),
        (43, 13, Cooldown(-1.0)),
        (44, 260, Damage(6.0)),
        (45, 260, CriticalDamage(12.0)),
        (46, 24, Damage(6.0)),
        (47, 24, CriticalDamage(12.0)),
        (48, 13, Damage(5.0)),
        (49, 13, CriticalDamage(12.0)),
        (50, 240, Damage(5.0)),
        (51, 240, CriticalDamage(10.0)),
        (52, 119, Damage(8.0)),
        (53, 119, CriticalDamage(12.0)),
        (54, 23, Damage(6.0)),
        (55, 23, CriticalDamage(12.0)),
        (59, 267, Cooldown(-900.0)),
        (60, 242, Cooldown(-10.0)),
        (61, 262, Damage(7.0)),
        (62, 262, CriticalDamage(14.0)),
        (63, 263, Damage(7.0)),
        (64, 263, CriticalDamage(14.0)),
        (65, 118, Damage(8.0)),
        (66, 118, CriticalDamage(12.0)),
        (67, 120, Damage(5.0)),
        (68, 120, CriticalDamage(12.0)),
        (69, 43, Damage(8.0)),
        (70, 43, CriticalDamage(15.0)),
        (71, 84, Healing(5.0)),
        (72, 82, Healing(5.0)),
        (76, 283, Cooldown(-900.0)),
        (77, 273, Healing(6.0)),
        (78, 295, Damage(5.0)),
        (79, 295, CriticalDamage(10.0)),
        (80, 286, Damage(10.0)),
        (81, 286, CriticalDamage(20.0)),
        (82, 287, Damage(7.0)),
        (83, 287, CriticalDamage(14.0)),
        (84, 289, Damage(5.0)),
        (85, 289, CriticalDamage(10.0)),
        (86, 294, Damage(5.0)),
        (87, 294, CriticalDamage(10.0)),
        (88, 281, Cooldown(-150.0)),
        (89, 279, Cooldown(-30.0)),
        (90, 296, Healing(5.0)),
        (94, 316, Damage(10.0)),
        (95, 316, CriticalDamage(15.0)),
        (96, 158, Healing(20.0)),
        (98, 302, Damage(8.0)),
        (99, 302, CriticalDamage(15.0)),
        (100, 303, Damage(5.0)),
        (101, 303, CriticalDamage(10.0)),
        (102, 310, Damage(5.0)),
        (103, 310, CriticalDamage(10.0)),
        (104, 149, Damage(10.0)),
        (106, 317, Damage(6.0)),
        (107, 317, CriticalDamage(12.0)),
        (108, 318, Damage(6.0)),
        (109, 318, CriticalDamage(12.0)),
        (110, 288, Damage(5.0)),
        (111, 288, CriticalDamage(12.0)),
        (112, 301, Damage(5.0)),
        (113, 301, CriticalDamage(12.0)),
    ]
};

/// Three supreme mods give a spell more targets, and then more range.
const CHAINS: [(u8, u16); 3] = [(25, 238), (97, 237), (105, 149)];

pub fn supreme(number: u8, grade: u8) -> Vec<Effect> {
    let mastery = |domain| vec![Effect::Mastery(domain, grown(150.0, grade).round() as u32)];
    match number {
        0 => vec![Effect::Dodge(grown(0.28, grade))],
        1 => vec![Effect::CriticalDamage(grown(2.0, grade))],
        2 => vec![Effect::LifeLeech(grown(2.0, grade))],
        3 => vec![Effect::ManaLeech(grown(0.8, grade))],
        5 => mastery(Domain::Green),
        21 | 39 | 56 | 73 | 91 => mastery(Domain::Purple),
        22 | 40 | 57 | 74 | 92 => mastery(Domain::Red),
        23 | 41 | 58 | 75 | 93 => mastery(Domain::Blue),
        _ => of_spell(number, grade),
    }
}

fn of_spell(number: u8, grade: u8) -> Vec<Effect> {
    if let Some((_, spell)) = CHAINS.iter().find(|(of, _)| *of == number) {
        let range = graded([0.0, 1.0, 2.0, 2.0], grade);
        let targets = Effect::Spell(*spell, Gain::Targets(graded([1.0, 1.0, 1.0, 2.0], grade)));
        let range = (range > 0.0).then_some(Effect::Spell(*spell, Gain::Range(range)));
        return range.into_iter().chain([targets]).collect();
    }
    let Some(&(_, spell, gain)) = SPELLS.iter().find(|(of, ..)| *of == number) else { return Vec::new() };
    let gain = match gain {
        Gain::Damage(share) => Gain::Damage(grown(share, grade)),
        Gain::Healing(share) => Gain::Healing(grown(share, grade)),
        Gain::CriticalDamage(share) => Gain::CriticalDamage(grown(share, grade)),
        other => other,
    };
    let momentum = graded([0.0, 0.33, 0.66, 1.0], grade);
    // A cooldown is as short in every grade.
    let chance = matches!(gain, Gain::Cooldown(_)) && momentum > 0.0;
    [Effect::Spell(spell, gain)].into_iter().chain(chance.then_some(Effect::Momentum(momentum))).collect()
}

/// The basic mods that there are.
pub fn basic_mods() -> impl Iterator<Item = u8> {
    (0..49).filter(|number| ![32, 42, 43].contains(number))
}

/// The supreme mods that the gems of a vocation may have.
pub fn supreme_mods(vocation: u8) -> impl Iterator<Item = u8> {
    let (own, later) = match vocation {
        1 => (6..24, 94..98),
        2 => (24..42, 98..102),
        3 => (42..59, 102..106),
        4 => (59..76, 106..110),
        _ => (76..94, 110..114),
    };
    let has_healing = matches!(vocation, 3 | 4);
    (0..6).filter(move |number| *number != 4 || has_healing).chain(own).chain(later)
}

/// Each mod with the best grade gives a point.
pub fn best_grades(wheel: &Wheel) -> u32 {
    let grades = wheel.basic_grades.iter().chain(&wheel.supreme_grades);
    grades.filter(|(_, grade)| *grade >= 3).count() as u32
}

/// The grade of a mod, from 0 to 3.
pub fn grade(wheel: &Wheel, number: u8, is_supreme: bool) -> u8 {
    let grades = if is_supreme { &wheel.supreme_grades } else { &wheel.basic_grades };
    grades.iter().find(|(of, _)| *of == number).map_or(0, |(_, grade)| *grade)
}

/// What a mod of this place of a gem does.
pub fn effects(wheel: &Wheel, number: u8, place: usize) -> Vec<Effect> {
    let is_supreme = place == SUPREME;
    let grade = grade(wheel, number, is_supreme);
    if is_supreme { supreme(number, grade) } else { basic(number, grade, wheel.vocation) }
}

/// What the gems give that are in open vessels.
pub fn in_vessels(wheel: &Wheel, gems: &[Option<u16>; 8], open: u8) -> Vec<Effect> {
    let places = gems.iter().zip(QUALITIES).take(open.into());
    let worn = places.filter_map(|(gem, quality)| own_gem(wheel, (*gem)?).filter(|gem| gem.quality == quality));
    worn.flat_map(|gem| gem.mods().enumerate().flat_map(|(place, number)| effects(wheel, number, place))).collect()
}

pub fn own_gem(wheel: &Wheel, id: u16) -> Option<&WheelGem> {
    wheel.gems.iter().find(|gem| gem.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_something_for_every_mod() {
        let missing = |effects: fn(u8) -> Vec<Effect>, all: u8| (0..all).filter(|&of| effects(of).is_empty()).collect();
        let without: Vec<u8> = missing(|number| basic(number, 0, 1), 60);
        assert_eq!(without, [32, 42, 43].into_iter().chain(49..60).collect::<Vec<_>>());
        let without: Vec<u8> = missing(|number| supreme(number, 0), 120);
        assert_eq!(without, (114..120).collect::<Vec<_>>());
    }

    #[test]
    fn each_supreme_mod_is_of_someone() {
        let mut all: Vec<_> = (1..=5).flat_map(supreme_mods).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all, (0..114).collect::<Vec<_>>());
        assert_eq!(basic_mods().count(), 46);
        assert_eq!(supreme_mods(1).count(), 27);
    }

    #[test]
    fn mods_grow_with_their_grade() {
        assert_eq!(basic(31, 0, 1), [Effect::Health(300.0)]);
        assert_eq!(basic(48, 3, 5), [Effect::Capacity(750.0)]);
        assert_eq!(basic(15, 3, 1), [Effect::Resistance(Element::Fire, 4.5), Effect::Resistance(Element::Earth, -2.0)]);
        assert_eq!(supreme(5, 3), [Effect::Mastery(Domain::Green, 225)]);
        assert_eq!(supreme(24, 0), [Effect::Spell(265, Gain::Cooldown(-900.0))]);
        assert_eq!(supreme(24, 3), [Effect::Spell(265, Gain::Cooldown(-900.0)), Effect::Momentum(1.0)]);
        assert_eq!(supreme(97, 0), [Effect::Spell(237, Gain::Targets(1.0))]);
        assert_eq!(supreme(97, 3), [Effect::Spell(237, Gain::Range(2.0)), Effect::Spell(237, Gain::Targets(2.0))]);
    }
}
