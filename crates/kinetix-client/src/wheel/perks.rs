// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the slices and the domains of the Wheel of Destiny give, with the numbers of the official client.

use super::board::{Domain, Small};

/// How the official client numbers what a full slice gives.
pub type Perk = u8;

pub const MANA_LEECH: Perk = 5;
pub const LIFE_LEECH: Perk = 6;
pub const VESSEL: Perk = 37;
pub const MASTERY: Perk = 46;
/// How many points a full slice of mastery counts for.
pub const MASTERY_POINTS: u32 = 125;
/// Full slices that raise a skill by one.
const SKILLS: [Perk; 4] = [7, 15, 34, 40];
/// Those that are neither leech, mastery nor something for a spell.
pub const SPECIALS: [Perk; 14] = [7, 8, 9, 15, 16, 17, 28, 34, 35, 23, 38, 39, 40, VESSEL];
/// Damage and healing that each stage of a large perk gives in all.
pub const STAGE_DAMAGE: [u32; 4] = [0, 4, 9, 20];

/// How a perk is told when it is added up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tally {
    /// Hundredths of a percent.
    Share(u32),
    Number(u32),
    /// I for one and II for two.
    Steps(u8),
    /// It is there or not.
    None,
}

pub fn tally(perk: Perk, count: u8) -> Tally {
    match perk {
        MANA_LEECH => Tally::Share(u32::from(count) * 25),
        LIFE_LEECH => Tally::Share(u32::from(count) * 75),
        MASTERY => Tally::Number(u32::from(count) * MASTERY_POINTS),
        VESSEL => Tally::Number(count.into()),
        _ if SKILLS.contains(&perk) => Tally::Number(count.into()),
        _ if augmentation(perk).is_some() => Tally::Steps(count),
        _ => Tally::None,
    }
}

/// How much of each thing a point gives to a vocation, from 1 to 5: hit points, mana and capacity.
pub fn each_point(vocation: u8) -> [u32; 3] {
    match vocation {
        1 => [3, 1, 5],
        2 => [2, 3, 4],
        3 | 4 => [1, 6, 2],
        _ => [2, 2, 5],
    }
}

/// Mitigation of each point, in thousandths of a percent.
pub const MITIGATION: u32 = 75;

/// Hit points, mana, capacity, and mitigation in thousandths of a percent, for so many points.
pub fn given(small: Small, vocation: u8, points: u32) -> [u32; 4] {
    let [health, mana, capacity] = each_point(vocation).map(|each| each * points);
    match small {
        Small::Health => [health, 0, 0, 0],
        Small::Mana => [0, mana, 0, 0],
        Small::HealthAndMana => [health, mana, 0, 0],
        Small::Capacity => [0, 0, capacity, 0],
        Small::Mitigation => [0, 0, 0, points * MITIGATION],
    }
}

/// Something that is better in a spell. Shares are in percent, and times in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gain {
    Mana(f64),
    Damage(f64),
    Healing(f64),
    Duration,
    Targets(f64),
    Cooldown(f64),
    GroupCooldown(f64),
    Area,
    Range(f64),
    LifeLeech(f64),
    CriticalDamage(f64),
    CriticalChance(f64),
    Shape,
    NextAttack(f64),
}

/// A full slice that makes spells better, and a second one that does it again.
#[derive(Debug)]
pub struct Augmentation {
    pub perk: Perk,
    /// Most are for a single spell, and have its name.
    pub spells: &'static [u16],
    pub first: &'static [Gain],
    pub second: &'static [Gain],
}

pub fn augmentation(perk: Perk) -> Option<&'static Augmentation> {
    AUGMENTATIONS.iter().find(|one| one.perk == perk)
}

use Gain::{
    Area, Cooldown, CriticalChance, CriticalDamage, Damage, Duration, GroupCooldown, Healing, LifeLeech, Mana,
    NextAttack, Range, Shape, Targets,
};

const fn of(perk: Perk, spells: &'static [u16], first: &'static [Gain], second: &'static [Gain]) -> Augmentation {
    Augmentation { perk, spells, first, second }
}

pub const AUGMENTATIONS: [Augmentation; 25] = [
    of(10, &[105], &[Mana(-30.0)], &[Damage(10.0)]),
    of(11, &[158], &[Healing(125.0)], &[Cooldown(-60.0)]),
    of(12, &[59], &[Damage(40.0)], &[Shape]),
    of(13, &[106], &[Cooldown(-2.0)], &[Damage(12.5)]),
    of(14, &[316], &[LifeLeech(15.0)], &[NextAttack(-25.0)]),
    of(18, &[124], &[Mana(-20.0)], &[Damage(10.0)]),
    of(19, &[302], &[Damage(8.0)], &[Damage(12.0)]),
    of(20, &[238], &[Targets(2.0)], &[Duration, Cooldown(-8.0)]),
    of(21, &[57], &[Cooldown(-2.0)], &[Damage(380.0)]),
    of(22, &[303], &[LifeLeech(10.0)], &[CriticalChance(10.0)]),
    of(24, &[240], &[CriticalDamage(15.0)], &[Damage(5.0)]),
    of(25, &[13], &[Area], &[Damage(10.0)]),
    of(26, &[149, 150, 151], &[Cooldown(-4.0)], &[Damage(50.0)]),
    of(27, &[24, 119], &[Damage(5.0)], &[Cooldown(-4.0), GroupCooldown(-4.0)]),
    of(29, &[317, 318], &[Cooldown(-2.0)], &[Targets(1.0)]),
    of(30, &[120], &[Damage(6.5)], &[LifeLeech(10.0)]),
    of(31, &[43], &[Damage(6.0)], &[Shape]),
    of(32, &[82], &[Healing(4.0)], &[Area]),
    of(33, &[84], &[Healing(4.0)], &[Healing(6.0)]),
    of(36, &[310], &[Cooldown(-2.0)], &[Damage(12.0)]),
    of(41, &[301], &[CriticalDamage(40.0)], &[Cooldown(-4.0)]),
    of(42, &[296], &[Healing(8.0)], &[Cooldown(-4.0)]),
    of(43, &[290], &[Cooldown(-4.0)], &[Damage(60.0)]),
    of(44, &[288], &[Targets(1.0)], &[Damage(18.0)]),
    of(45, &[287], &[Range(1.0)], &[Damage(15.0)]),
];

/// The numbers in the text of a large perk: the same in every stage, or one for each.
#[derive(Debug, Clone, Copy)]
pub enum Number {
    Always(&'static str),
    Each([&'static str; 3]),
}

/// Which of the large perks a domain has, from 0 to 15: the first is the same for everyone.
pub fn large(domain: Domain, vocation: u8) -> u8 {
    match domain {
        Domain::Green => 0,
        Domain::Red => large_of(vocation),
        Domain::Blue => large_of(vocation) + 1,
        Domain::Purple => large_of(vocation) + 2,
    }
}

fn large_of(vocation: u8) -> u8 {
    vocation.clamp(1, 5) * 3 - 2
}

/// The numbers of a large perk, by the names that its text has for them.
pub fn numbers(large: u8) -> &'static [Number] {
    use Number::{Always, Each};
    const LIFE: Number = Each(["20%", "25%", "30%"]);
    const AVATAR: &[Number] =
        &[Always("15"), Each(["5%", "10%", "15%"]), Each(["5%", "10%", "15%"]), Each(["120", "90", "60"])];
    match large {
        0 => &[LIFE, Always("60"), Each(["30h", "20h", "10h"])],
        1 => &[Each(["2", "3", "4"]), Each(["100%", "125%", "150%"]), Always("30%"), Each(["18", "14", "10"])],
        2 => &[Each(["14%", "12%", "10%"])],
        4 => &[Each(["26", "20", "14"])],
        5 => &[Each(["8%", "10%", "12%"]), Each(["32", "28", "24"])],
        7 => &[
            Each(["25%", "40%", "70%"]),
            Always("1"),
            Always("3"),
            Each(["10%", "12%", "14%"]),
            Each(["30%", "36%", "42%"]),
        ],
        8 => &[Each(["2%", "3%", "4%"]), Each(["2%", "3%", "4%"]), Each(["15%", "25.5%", "30%"])],
        10 => &[Each(["5%", "7.5%", "10%"])],
        11 => &[Each(["20%", "40%", "60%"]), Always("60%"), Each(["22", "18", "14"])],
        13 => &[Each(["37.5%", "50%", "62.5%"]), Each(["24", "20", "16"])],
        14 => &[Each(["1%", "2%", "3%"]), Each(["100%", "200%", "300%"])],
        _ => AVATAR,
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::{BOARD, DOMAINS};
    use super::*;

    #[test]
    fn every_slice_gives_something_that_is_known() {
        for vocation in 1..=5 {
            for slice in &BOARD {
                let perk = slice.perk(vocation);
                let is_known = SPECIALS.contains(&perk) || [MANA_LEECH, LIFE_LEECH, MASTERY].contains(&perk);
                assert!(is_known || augmentation(perk).is_some(), "{perk}");
            }
        }
    }

    #[test]
    fn each_vocation_has_its_large_perks() {
        let all: Vec<_> = (1..=5).flat_map(|own| DOMAINS.map(|domain| large(domain, own))).collect();
        assert_eq!(all[..8], [0, 1, 2, 3, 0, 4, 5, 6]);
        assert_eq!(all[16..], [0, 13, 14, 15]);
    }

    #[test]
    fn perks_add_up() {
        assert_eq!(tally(MANA_LEECH, 3), Tally::Share(75));
        assert_eq!(tally(MASTERY, 2), Tally::Number(250));
        assert_eq!(tally(12, 2), Tally::Steps(2));
        assert_eq!(tally(8, 1), Tally::None);
        assert_eq!(given(Small::HealthAndMana, 3, 200), [200, 1200, 0, 0]);
        assert_eq!(given(Small::Mitigation, 1, 100), [0, 0, 0, 7500]);
    }
}
