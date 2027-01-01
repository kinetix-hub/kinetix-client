// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each charm is. The server only tells its number, so that its name, its price and how strong it is are here, as in
//! the official client.

/// How strong it is at each tier, in hundredths of a percent.
type Strength = [u32; 3];
type Costs = [u32; 3];

const PLAIN: Strength = [500, 1000, 1100];
const FAIR: Strength = [600, 900, 1200];
const SMALL: Costs = [240, 360, 1200];
const MEDIUM: Costs = [320, 480, 1600];
const LARGE: Costs = [400, 600, 2000];
const HUGE: Costs = [600, 900, 3000];
/// Of every minor charm, in echoes.
const ECHOES: Costs = [100, 150, 225];

#[derive(Debug, PartialEq, Eq)]
pub struct CharmKind {
    pub name: &'static str,
    /// Of its picture, and of its text in the language files.
    pub key: &'static str,
    pub is_major: bool,
    strength: Strength,
    costs: Costs,
}

/// In the order of their numbers.
// ASSUMED(15.40): the prices and the strengths are the ones of the server of the project: the official client writes them
// inside of its code, where they were not read.
const KINDS: [CharmKind; 25] = [
    major("Wound", "wound", PLAIN, SMALL),
    major("Enflame", "enflame", PLAIN, LARGE),
    major("Poison", "poison", PLAIN, SMALL),
    major("Freeze", "freeze", PLAIN, MEDIUM),
    major("Zap", "zap", PLAIN, MEDIUM),
    major("Curse", "curse", PLAIN, [360, 540, 1800]),
    minor("Cripple", "cripple", FAIR),
    major("Parry", "parry", PLAIN, LARGE),
    major("Dodge", "dodge", PLAIN, SMALL),
    minor("Adrenaline Burst", "adrenaline-burst", FAIR),
    minor("Numb", "numb", FAIR),
    minor("Cleanse", "cleanse", FAIR),
    minor("Bless", "bless", FAIR),
    minor("Scavenge", "scavenge", [6000, 9000, 12_000]),
    minor("Gut", "gut", FAIR),
    major("Low Blow", "low-blow", [400, 800, 900], [800, 1200, 4000]),
    major("Divine Wrath", "divine-wrath", PLAIN, HUGE),
    minor("Vampiric Embrace", "vampiric-embrace", [160, 240, 320]),
    minor("Void's Call", "voids-call", [80, 120, 160]),
    major("Savage Blow", "savage-blow", [2000, 4000, 4400], [800, 1200, 4000]),
    minor("Fatal Hold", "fatal-hold", [3000, 4500, 6000]),
    minor("Void Inversion", "void-inversion", [2000, 3000, 4000]),
    major("Carnage", "carnage", [1000, 2000, 2200], HUGE),
    major("Overpower", "overpower", PLAIN, HUGE),
    major("Overflux", "overflux", PLAIN, HUGE),
];

const fn major(name: &'static str, key: &'static str, strength: Strength, costs: Costs) -> CharmKind {
    CharmKind { name, key, is_major: true, strength, costs }
}

const fn minor(name: &'static str, key: &'static str, strength: Strength) -> CharmKind {
    CharmKind { name, key, is_major: false, strength, costs: ECHOES }
}

pub fn kind(number: u8) -> Option<&'static CharmKind> {
    KINDS.get(usize::from(number))
}

impl CharmKind {
    /// What the next tier costs, in charm points or in echoes. There is none after the last one.
    pub fn cost(&self, tier: u8) -> Option<u32> {
        self.costs.get(usize::from(tier)).copied()
    }

    /// In percent. Before it is unlocked, as it would be with the first tier.
    pub fn percent(&self, tier: u8) -> f64 {
        let strength = self.strength.get(usize::from(tier.max(1)) - 1).copied().unwrap_or_default();
        f64::from(strength) / 100.0
    }
}
