// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the character and its friends alive.

use kinetix_assets::{Parameter, Spell, SpellGroup};

use crate::arbiter::Doing;
use crate::potions::potion;
use crate::view::{Friend, Obstacle, View, is_below};

const SHIELD: &str = "utamo vita";
/// The strongest first.
const HASTES: [&str; 2] = ["utani gran hur", "utani hur"];
/// They last, so another one is only cast when the character is no longer quick.
const QUICK: [&str; 3] = ["utani hur", "utani gran hur", "utani tempo hur"];
/// Support that is no help in a fight, or that is of another part of this.
const NO_SUPPORT: [&str; 13] = [
    "exevo",
    "exani",
    "exiva",
    "exeta con",
    "exana vita",
    "exana ina",
    "utana vid",
    "utevo lux",
    "utevo gran lux",
    "utevo vis lux",
    "utevo res",
    "utevo gran res",
    SHIELD,
];

/// Turned on or off, and the percent under which it acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    pub is_on: bool,
    pub below: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellRow {
    pub limit: Limit,
    pub spell: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched {
    Life,
    Mana,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PotionRow {
    pub limit: Limit,
    pub potion: Option<u16>,
    pub watches: Watched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friends {
    pub row: SpellRow,
    /// Who is healed. `None` for the ones of the party.
    pub names: Option<Vec<String>>,
}

/// When the spell of support is cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    LifeBelow,
    /// This many are near.
    Monsters(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Support {
    pub row: SpellRow,
    pub when: When,
}

/// All that the player chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Healing {
    pub spells: Vec<SpellRow>,
    pub potions: Vec<PotionRow>,
    pub friends: Friends,
    pub shield: Limit,
    pub support: Support,
    /// Always quick, also in a protection zone when the second is true.
    pub haste: (bool, bool),
}

/// What a spell is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Own,
    Friend,
    Support,
}

/// Whether a spell does what is asked there.
pub fn fits(spell: &Spell, wanted: Use) -> bool {
    let is_healing = spell.group == SpellGroup::Healing && spell.rune.is_none() && !spell.is_aimed;
    let starts = |words: &str| spell.words.starts_with(words);
    match wanted {
        Use::Own => is_healing && spell.parameter == Parameter::None && starts("exura"),
        Use::Friend => is_healing && spell.parameter == Parameter::Name && starts("exura"),
        // One that is cast again to be turned off, such as a stance, is not cast from here.
        Use::Support => {
            let helps = spell.group == SpellGroup::Support
                && !matches!(spell.second_group, SpellGroup::Stance | SpellGroup::Crippling);
            let heals_slowly = is_healing && starts("utura");
            spell.parameter == Parameter::None
                && spell.rune.is_none()
                && !spell.is_aimed
                && (helps || heals_slowly)
                && !NO_SUPPORT.iter().any(|words| starts(words))
        }
    }
}

/// Why this character cannot cast it now, besides having to wait.
pub(crate) fn obstacle_of(spell: &Spell, view: &View<'_>) -> Option<Obstacle> {
    let is_of_vocation = spell.vocations.is_empty() || view.vocation.is_some_and(|own| spell.vocations.contains(&own));
    if !is_of_vocation {
        Some(Obstacle::OtherVocation)
    } else if u32::from(view.level) < spell.level {
        Some(Obstacle::LowLevel)
    } else if spell.is_premium && !view.has_premium {
        Some(Obstacle::NeedsPremium)
    } else if !view.game.knows(spell) {
        Some(Obstacle::NotLearnt)
    } else if i64::from(view.mana.0) < view.game.mana_of(spell) {
        Some(Obstacle::NoMana)
    } else {
        None
    }
}

/// The spell of a row, or why it cannot be cast.
fn chosen<'a>(row: &SpellRow, wanted: Use, view: &View<'a>) -> Result<&'a Spell, Obstacle> {
    let spell = view.game.spell(row.spell.ok_or(Obstacle::NothingChosen)?).ok_or(Obstacle::WrongKind)?;
    if !fits(spell, wanted) {
        return Err(Obstacle::WrongKind);
    }
    obstacle_of(spell, view).map_or(Ok(spell), Err)
}

/// The spell of a row that can be cast at this moment.
fn ready<'a>(row: &SpellRow, wanted: Use, view: &View<'a>) -> Option<&'a Spell> {
    chosen(row, wanted, view).ok().filter(|spell| view.game.is_ready(spell))
}

impl SpellRow {
    pub fn obstacle(&self, wanted: Use, view: &View<'_>) -> Option<Obstacle> {
        self.limit.is_on.then(|| chosen(self, wanted, view).err())?
    }
}

impl PotionRow {
    pub fn obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        if !self.limit.is_on {
            return None;
        }
        let Some(id) = self.potion else { return Some(Obstacle::NothingChosen) };
        let Some(potion) = potion(id) else { return Some(Obstacle::WrongKind) };
        let gives = if self.watches == Watched::Life { potion.gives_life } else { potion.gives_mana };
        let wrong = (!gives).then_some(Obstacle::WrongKind);
        wrong.or(potion.obstacle(view)).or((view.game.amount(id) == 0).then_some(Obstacle::NoneLeft))
    }
}

impl Healing {
    /// Something of it is on.
    pub fn is_on(&self) -> bool {
        self.spells.iter().any(|row| row.limit.is_on)
            || self.potions.iter().any(|row| row.limit.is_on)
            || [self.friends.row.limit, self.shield, self.support.row.limit].iter().any(|limit| limit.is_on)
            || self.haste.0
    }

    pub fn friends_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        let has_nobody = self.friends.row.limit.is_on && self.friends.names.as_ref().is_some_and(Vec::is_empty);
        self.friends.row.obstacle(Use::Friend, view).or(has_nobody.then_some(Obstacle::NoNames))
    }

    pub fn shield_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        if !self.shield.is_on {
            return None;
        }
        let safe = view.is_safe.then_some(Obstacle::InProtection);
        view.game.spell_of(SHIELD).map_or(Some(Obstacle::WrongKind), |spell| obstacle_of(spell, view)).or(safe)
    }

    pub fn support_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        let safe = (self.support.row.limit.is_on && view.is_safe).then_some(Obstacle::InProtection);
        self.support.row.obstacle(Use::Support, view).or(safe)
    }

    pub fn haste_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        let (is_on, also_safe) = self.haste;
        if !is_on {
            return None;
        }
        let obstacles =
            HASTES.iter().filter_map(|words| view.game.spell_of(words)).map(|spell| obstacle_of(spell, view));
        // The weakest is the one that everyone reaches first.
        let last = obstacles.reduce(|best, next| if best.is_none() { best } else { next });
        let safe = (view.is_safe && !also_safe).then_some(Obstacle::InProtection);
        last.unwrap_or(Some(Obstacle::WrongKind)).or(safe)
    }

    /// What would be done now, the most urgent first.
    pub(crate) fn suggest(&self, view: &View<'_>) -> Vec<Doing> {
        let mut wanted = Vec::new();
        wanted.extend(self.own_spell(view));
        // One potion at a time: the mana waits for the life.
        let of_life = self.drink(Watched::Life, view.life, view);
        // Anything else would end the training.
        if view.is_training {
            wanted.extend(of_life);
            return wanted;
        }
        wanted.extend(of_life.or_else(|| self.drink(Watched::Mana, view.mana, view)));
        wanted.extend(self.heal_friend(view));
        wanted.extend(self.raise_shield(view));
        wanted.extend(self.be_quick(view));
        wanted.extend(self.give_support(view));
        wanted
    }

    /// Of the limits that were reached, the lowest one is the most urgent.
    fn own_spell(&self, view: &View<'_>) -> Option<Doing> {
        let reached = self.spells.iter().filter(|row| row.limit.is_on && is_below(view.life, row.limit.below));
        let ready = reached.filter_map(|row| Some((row.limit.below, ready(row, Use::Own, view)?)));
        ready.min_by_key(|(below, _)| *below).map(|(_, spell)| Doing::cast(spell, None))
    }

    fn drink(&self, watched: Watched, left: (u32, u32), view: &View<'_>) -> Option<Doing> {
        let reached = |row: &&PotionRow| {
            row.limit.is_on && row.watches == watched && is_below(left, row.limit.below) && row.obstacle(view).is_none()
        };
        let row = self.potions.iter().filter(reached).min_by_key(|row| row.limit.below)?;
        view.game.can_use().then_some(Doing::Drink { potion: row.potion? })
    }

    fn heal_friend(&self, view: &View<'_>) -> Option<Doing> {
        let Friends { row, names } = &self.friends;
        let is_chosen = |friend: &&Friend| match names {
            Some(names) => names.iter().any(|name| name.eq_ignore_ascii_case(&friend.name)),
            None => friend.is_in_party,
        };
        // Without any life, it is gone or was only just seen.
        let is_weak = |friend: &&Friend| friend.life > 0 && friend.life < row.limit.below;
        let weakest = || view.friends.iter().filter(is_chosen).filter(is_weak).min_by_key(|friend| friend.life);
        if !row.limit.is_on {
            return None;
        }
        Some(Doing::cast(ready(row, Use::Friend, view)?, Some(&weakest()?.name)))
    }

    fn raise_shield(&self, view: &View<'_>) -> Option<Doing> {
        let is_low = view.shield.1 == 0 || is_below(view.shield, self.shield.below);
        if !self.shield.is_on || !is_low || self.shield_obstacle(view).is_some() {
            return None;
        }
        let spell = view.game.spell_of(SHIELD).filter(|spell| view.game.is_ready(spell))?;
        Some(Doing::cast(spell, None))
    }

    fn be_quick(&self, view: &View<'_>) -> Option<Doing> {
        let (is_on, also_safe) = self.haste;
        if !is_on || view.is_hasted || (view.is_safe && !also_safe) {
            return None;
        }
        let spells = HASTES.iter().filter_map(|words| view.game.spell_of(words));
        let best = spells.into_iter().find(|spell| obstacle_of(spell, view).is_none())?;
        view.game.is_ready(best).then(|| Doing::cast(best, None))
    }

    fn give_support(&self, view: &View<'_>) -> Option<Doing> {
        let row = &self.support.row;
        let is_time = match self.support.when {
            When::LifeBelow => is_below(view.life, row.limit.below),
            When::Monsters(least) => view.monsters_near() >= least.max(1) as usize,
        };
        if !row.limit.is_on || !is_time || view.is_safe {
            return None;
        }
        let spell = ready(row, Use::Support, view)?;
        let has_it = (view.is_hasted && QUICK.contains(&spell.words.as_str()))
            || (view.is_strengthened && spell.words.contains(" mas "));
        (!has_it).then(|| Doing::cast(spell, None))
    }
}
