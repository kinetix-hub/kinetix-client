// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the bot sees of the game when it decides.

use kinetix_assets::{Spell, Vocation};
use kinetix_core::{Direction, Position};

use crate::areas::distance;

/// How far a monster is when it counts as near, in steps.
const NEAR: i32 = 3;

/// Someone who may be healed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub name: String,
    /// In a hundred.
    pub life: u8,
    pub is_in_party: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monster {
    pub id: u32,
    pub at: Position,
    /// In a hundred.
    pub life: u8,
    /// Nothing is between it and the character.
    pub is_clear: bool,
}

/// Who is attacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub id: u32,
    pub at: Position,
    pub is_clear: bool,
    /// And not a player.
    pub is_monster: bool,
}

/// Who is where, on the floor of the character.
pub struct Field<'a> {
    pub own: Position,
    pub looks: Direction,
    pub target: Option<Target>,
    pub monsters: &'a [Monster],
    /// Where the players that are not in the party are.
    pub strangers: &'a [Position],
    /// The player does not follow anyone nor goes anywhere that an attack would stop.
    pub can_choose: bool,
    /// The player just attacked with something, so the next attack is also left to the player.
    pub is_by_hand: bool,
}

/// What is asked only when it is needed.
pub trait Game {
    fn spell(&self, id: u16) -> Option<&Spell>;
    fn spell_of(&self, words: &str) -> Option<&Spell>;
    fn knows(&self, spell: &Spell) -> bool;
    /// How much mana it takes from this character.
    fn mana_of(&self, spell: &Spell) -> i64;
    /// Nothing of it nor of its groups waits.
    fn is_ready(&self, spell: &Spell) -> bool;
    /// The same for the rune that the spell makes.
    fn is_rune_ready(&self, spell: &Spell) -> bool;
    /// A stance that is on.
    fn is_kept(&self, spell: &Spell) -> bool;
    /// Another thing can be used.
    fn can_use(&self) -> bool;
    /// How many of a thing the character carries.
    fn amount(&self, thing: u16) -> u32;
}

pub struct View<'a> {
    /// What there is and the most that there can be.
    pub life: (u32, u32),
    pub mana: (u32, u32),
    /// Of the magic shield. Nothing when it is not on.
    pub shield: (u32, u32),
    pub level: u16,
    pub magic: u32,
    pub vocation: Option<Vocation>,
    pub has_premium: bool,
    /// In a protection zone.
    pub is_safe: bool,
    pub is_hasted: bool,
    /// Under one of the spells that help a whole party.
    pub is_strengthened: bool,
    /// On a dummy, until the character does something else.
    pub is_training: bool,
    /// Nothing before the server tells where the character is.
    pub field: Option<Field<'a>>,
    /// The others that are seen.
    pub friends: &'a [Friend],
    pub game: &'a dyn Game,
}

impl View<'_> {
    pub(crate) fn monsters_near(&self) -> usize {
        let count =
            |field: &Field<'_>| field.monsters.iter().filter(|monster| distance(field.own, monster.at) <= NEAR).count();
        self.field.as_ref().map_or(0, count)
    }
}

/// Whether what is left is less than this part of the whole.
pub(crate) fn is_below((now, most): (u32, u32), percent: u8) -> bool {
    u64::from(now) * 100 < u64::from(most) * u64::from(percent)
}

/// Why something that is on cannot be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    NothingChosen,
    /// Not one that does what is asked here.
    WrongKind,
    OtherVocation,
    LowLevel,
    LowMagic,
    NeedsPremium,
    NotLearnt,
    NoMana,
    NoneLeft,
    NoNames,
    InProtection,
    NoRoute,
    /// Nobody is chosen to be attacked, so nobody is fought.
    NoTargets,
    /// Nowhere is chosen for what is looted, so the server gives nothing.
    NoPlace,
    /// It is only done in a protection zone.
    Unprotected,
    NoDummy,
    /// What it is done with is not carried.
    NoTool,
}

impl Obstacle {
    /// The name of its text.
    pub fn name(self) -> &'static str {
        match self {
            Self::NothingChosen => "nothing-chosen",
            Self::WrongKind => "wrong-kind",
            Self::OtherVocation => "other-vocation",
            Self::LowLevel => "low-level",
            Self::LowMagic => "low-magic",
            Self::NeedsPremium => "needs-premium",
            Self::NotLearnt => "not-learnt",
            Self::NoMana => "no-mana",
            Self::NoneLeft => "none-left",
            Self::NoNames => "no-names",
            Self::InProtection => "in-protection",
            Self::NoRoute => "no-route",
            Self::NoTargets => "no-targets",
            Self::NoPlace => "no-place",
            Self::Unprotected => "unprotected",
            Self::NoDummy => "no-dummy",
            Self::NoTool => "no-tool",
        }
    }

    /// Goes away by itself during a hunt, so it is no mistake of the player.
    pub fn is_passing(self) -> bool {
        matches!(self, Self::NoMana | Self::InProtection)
    }
}
