// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done again and again between the fights: eating, training, changing coins and using the corpses.
//!
//! One thing at a time, after everything that keeps the character alive, and nothing that the server keeps refusing.

use kinetix_assets::{Parameter, Spell, SpellGroup};
use kinetix_core::Position;

use crate::arbiter::Doing;
use crate::combat::{is_attack, is_stance};
use crate::healing::obstacle_of;
use crate::view::{Obstacle, View};

/// Takes leather and other parts of a corpse, and the one that turns vampires and demons into dust.
pub const KNIFE: u16 = 5908;
pub const STAKE: u16 = 5942;
/// How many coins are worth one of the next kind, and the ones that have a next kind.
pub const PILE: u8 = 100;
pub const COINS: [u16; 2] = [3031, 3035];

/// Between one of these things and the next one.
const PACE: u64 = 1_200;
/// What is eaten takes a while to be told.
const SWALLOW: u64 = 3_000;
/// With less food than this, in seconds, something is eaten.
const HUNGER: u32 = 60;
/// How many times in a row the server can do nothing, and how long it is then left alone.
const TRIES: u32 = 3;
const REST: u64 = 60_000;
/// A dummy has to be left alone between two trainings, and trying again costs nothing.
const EXERCISE: u64 = 11_000;
/// Without the hunt, the player has this long to take what is in the corpse.
const LOOT: u64 = 3_000;
/// Who is attacked this near needs the hands of the character.
const CLOSE: u16 = 3;
const CORPSE_TRIES: u32 = 2;

/// Only common food. Dishes that give something more, and sweets of events, are for the player to use.
// ASSUMED(15.40): the files of the game do not say what can be eaten. These are the ones of our server.
const FOOD: [u16; 32] = [
    3582, 3583, 3725, 3577, 3578, 3579, 3600, 3602, 3601, 3607, 3606, 3585, 3586, 3587, 3592, 3593, 3595, 3596, 3597,
    3723, 3724, 3726, 3727, 3728, 3729, 3731, 3732, 7158, 7159, 12_310, 21_146, 22_187,
];

/// The dummies that can be trained on.
pub const DUMMIES: [u16; 8] = [28_558, 28_559, 28_560, 28_561, 28_562, 28_563, 28_564, 28_565];

/// The exercise weapons, by kind: the first ones, the durable and the lasting ones.
const NEAR: [[u16; 3]; 5] = [
    [28_552, 35_279, 35_285],
    [28_553, 35_280, 35_286],
    [28_554, 35_281, 35_287],
    [44_065, 44_066, 44_067],
    [50_293, 50_294, 50_295],
];
const FAR: [[u16; 3]; 3] = [[28_555, 35_282, 35_288], [28_556, 35_283, 35_289], [28_557, 35_284, 35_290]];

/// The corpses that give something, as they fall and a little later.
// ASSUMED(15.40): the files of the game do not say which ones. These are the ones of our server and of the OTClient.
const SKINNED: [u16; 46] = [
    4011, 5969, 4052, 5982, 4047, 5981, 4057, 5983, 21_092, 21_091, 21_096, 21_095, 21_100, 21_099, 21_000, 21_001,
    21_004, 21_005, 20_996, 20_997, 4324, 6040, 4327, 6041, 4321, 4239, 10_368, 10_371, 10_360, 10_363, 10_352, 10_355,
    10_364, 10_367, 10_356, 10_359, 4025, 5973, 4062, 5984, 4112, 5999, 4212, 6030, 22_743, 22_742,
];
const STAKED: [u16; 10] = [4097, 5995, 4137, 6006, 8738, 8744, 8109, 8110, 18_958, 18_961];

/// The weapons for training, without the ones of the same kind beside each other.
pub fn weapons() -> impl Iterator<Item = u16> {
    (0..3).flat_map(|size| NEAR.iter().chain(&FAR).filter_map(move |kind| kind.get(size)).copied())
}

/// Whether it reaches a dummy that is not beside the character.
pub fn is_far(weapon: u16) -> bool {
    FAR.iter().flatten().any(|other| *other == weapon)
}

/// Whether casting a spell only spends mana, with nothing to choose and nothing that is turned off by it.
pub fn trains(spell: &Spell) -> bool {
    spell.rune.is_none()
        && spell.parameter == Parameter::None
        && !spell.is_aimed
        && !spell.can_turn
        && spell.mana > 0
        && spell.soul == 0
        && matches!(spell.group, SpellGroup::Healing | SpellGroup::Support)
        && !is_attack(spell)
        && !is_stance(spell)
}

/// Casts a spell when there is at least this much mana, in a hundred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Training {
    pub is_on: bool,
    pub from: u8,
    pub spell: Option<u16>,
}

/// Uses a weapon on a dummy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exercise {
    pub is_on: bool,
    pub weapon: Option<u16>,
}

/// All that the player chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Routine {
    pub eats: bool,
    pub training: Training,
    pub exercise: Exercise,
    pub changes_coins: bool,
    pub skins: bool,
    pub stakes: bool,
    /// Enters again when the connection is lost.
    pub returns: bool,
}

/// A thing beside the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corpse {
    pub at: Position,
    pub item: u16,
    /// The server marks something in it for the character.
    pub has_loot: bool,
}

/// A whole pile of coins in an open container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pile {
    pub window: u8,
    pub slot: u8,
    pub coin: u16,
}

/// What the routine looks at, besides the character.
pub struct Reach<'a> {
    /// Seconds of food left.
    pub food: u32,
    /// The player has the legs of the character.
    pub is_by_hand: bool,
    /// The hunt is on, and it takes what is in the corpses.
    pub hunts: bool,
    pub loots: bool,
    /// The nearest dummy, for a weapon that reaches far or not.
    pub dummy: &'a dyn Fn(bool) -> Option<Position>,
    pub coins: &'a dyn Fn() -> Option<Pile>,
    /// What is on top of the tiles beside the character.
    pub corpses: &'a dyn Fn() -> Vec<Corpse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chore {
    Eat(u16),
    Exercise {
        weapon: u16,
        at: Position,
    },
    Change(Pile),
    /// Uses the knife or the stake on a corpse.
    Open {
        tool: u16,
        at: Position,
        corpse: u16,
    },
}

/// Something that should make a number change.
#[derive(Debug, Default)]
struct Trial {
    before: u32,
    tries: u32,
    until: u64,
}

impl Trial {
    /// Whether it is worth asking again, when there is this much of it now.
    fn may(&mut self, left: u32, now: u64) -> bool {
        if now < self.until {
            return false;
        }
        if self.tries > 0 && left != self.before {
            self.tries = 0;
        }
        if self.tries >= TRIES {
            (self.tries, self.until) = (0, now + REST);
            return false;
        }
        self.before = left;
        true
    }

    fn did(&mut self) {
        self.tries += 1;
    }
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    corpse: Corpse,
    since: u64,
    tries: u32,
    sent: Option<u64>,
}

/// Where the routine is.
#[derive(Debug, Default)]
pub struct Chores {
    corpses: Vec<Seen>,
    food: Trial,
    coins: Trial,
    /// Nothing else before this.
    until: u64,
    exercise_from: u64,
}

impl Chores {
    /// Follows the corpses around. True while the character should not walk away from one.
    pub fn follow(&mut self, routine: &Routine, view: &View<'_>, reach: &Reach<'_>, now: u64) -> bool {
        if !(routine.skins || routine.stakes) || reach.is_by_hand {
            self.corpses.clear();
            return false;
        }
        let before = std::mem::take(&mut self.corpses);
        for corpse in (reach.corpses)() {
            if routine.tool(corpse.item).is_none_or(|tool| view.game.amount(tool) == 0) {
                continue;
            }
            let known = before.iter().find(|seen| seen.corpse.at == corpse.at);
            let seen = match known {
                Some(seen) if seen.corpse.item == corpse.item => Seen { corpse, ..*seen },
                // The same one a little later, or another one that fell there.
                known => Seen { corpse, since: known.map_or(now, |seen| seen.since), tries: 0, sent: None },
            };
            self.corpses.push(seen);
        }
        self.corpses.iter().any(|seen| seen.is_wanted(reach, now))
    }

    /// What to do now, when nothing more urgent was chosen.
    pub(crate) fn suggest(&mut self, routine: &Routine, view: &View<'_>, reach: &Reach<'_>, now: u64) -> Option<Doing> {
        // Using anything or casting ends the training.
        if now < self.until || view.is_training || !view.game.can_use() {
            return None;
        }
        let is_fighting = view.field.as_ref().is_none_or(|field| field.target.is_some());
        // One that is far, and may never come, does not stop the knife.
        let is_close = view.field.as_ref().is_none_or(|field| {
            let far = |one: u16, other: u16| one.abs_diff(other);
            let (own, target) = (field.own, field.target.map(|target| target.at));
            target.is_some_and(|at| at.z == own.z && far(at.x, own.x).max(far(at.y, own.y)) <= CLOSE)
        });
        if let Some(seen) = self.corpses.iter().find(|seen| !is_close && seen.is_ready(reach, now))
            && let Some(tool) = routine.tool(seen.corpse.item)
        {
            return Some(Doing::Chore(Chore::Open { tool, at: seen.corpse.at, corpse: seen.corpse.item }));
        }
        if let Some(spell) = routine.training.spell_now(view).filter(|_| !is_fighting) {
            return Some(Doing::cast(spell, None));
        }
        if routine.eats
            && reach.food < HUNGER
            && let Some(food) = food(view)
            && self.food.may(view.game.amount(food), now)
        {
            return Some(Doing::Chore(Chore::Eat(food)));
        }
        if routine.changes_coins
            && let Some(pile) = (reach.coins)()
            && self.coins.may(view.game.amount(pile.coin), now)
        {
            return Some(Doing::Chore(Chore::Change(pile)));
        }
        let can_exercise = now >= self.exercise_from && !is_fighting && !reach.is_by_hand && !reach.hunts;
        if can_exercise && routine.exercise.is_on && routine.exercise_obstacle(view, reach).is_none() {
            let weapon = routine.exercise.weapon?;
            return Some(Doing::Chore(Chore::Exercise { weapon, at: (reach.dummy)(is_far(weapon))? }));
        }
        None
    }

    /// It really left.
    pub(crate) fn did(&mut self, chore: &Chore, now: u64) {
        self.until = now + PACE;
        match chore {
            Chore::Eat(_) => {
                self.food.did();
                self.until = now + SWALLOW;
            }
            Chore::Change(_) => self.coins.did(),
            Chore::Exercise { .. } => self.exercise_from = now + EXERCISE,
            Chore::Open { at, .. } => {
                if let Some(seen) = self.corpses.iter_mut().find(|seen| seen.corpse.at == *at) {
                    (seen.tries, seen.sent) = (seen.tries + 1, Some(now));
                }
            }
        }
    }

    /// When something that waits no longer does.
    pub(crate) fn wake_at(&self, now: u64) -> Option<u64> {
        let corpses = self.corpses.iter().flat_map(|seen| [Some(seen.since + LOOT), seen.sent.map(|at| at + PACE)]);
        let others = [self.until, self.exercise_from, self.food.until, self.coins.until];
        corpses.flatten().chain(others).filter(|at| *at > now).min()
    }
}

impl Seen {
    fn is_answered(&self, now: u64) -> bool {
        self.sent.is_none_or(|sent| now >= sent + PACE)
    }

    /// What is in it goes first. The hunt takes it at once, or leaves it.
    fn is_free(&self, reach: &Reach<'_>, now: u64) -> bool {
        if reach.hunts { !(reach.loots && self.corpse.has_loot) } else { now >= self.since + LOOT }
    }

    fn is_ready(&self, reach: &Reach<'_>, now: u64) -> bool {
        self.tries < CORPSE_TRIES && self.is_answered(now) && self.is_free(reach, now)
    }

    fn is_wanted(&self, reach: &Reach<'_>, now: u64) -> bool {
        self.is_ready(reach, now) || !self.is_answered(now)
    }
}

fn food(view: &View<'_>) -> Option<u16> {
    FOOD.into_iter().find(|food| view.game.amount(*food) > 0)
}

impl Training {
    fn spell_now<'a>(&self, view: &View<'a>) -> Option<&'a Spell> {
        let has_enough = u64::from(view.mana.0) * 100 >= u64::from(view.mana.1) * u64::from(self.from);
        if !self.is_on || !has_enough {
            return None;
        }
        self.chosen(view).ok().filter(|spell| view.game.is_ready(spell))
    }

    fn chosen<'a>(&self, view: &View<'a>) -> Result<&'a Spell, Obstacle> {
        let spell = view.game.spell(self.spell.ok_or(Obstacle::NothingChosen)?).ok_or(Obstacle::WrongKind)?;
        if !trains(spell) {
            return Err(Obstacle::WrongKind);
        }
        obstacle_of(spell, view).map_or(Ok(spell), Err)
    }
}

impl Routine {
    /// Something of it is on.
    pub fn is_on(&self) -> bool {
        self.eats || self.training.is_on || self.exercise.is_on || self.changes_coins || self.skins || self.stakes
    }

    fn tool(&self, corpse: u16) -> Option<u16> {
        if self.skins && SKINNED.contains(&corpse) {
            Some(KNIFE)
        } else if self.stakes && STAKED.contains(&corpse) {
            Some(STAKE)
        } else {
            None
        }
    }

    pub fn food_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        (self.eats && food(view).is_none()).then_some(Obstacle::NoneLeft)
    }

    pub fn training_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        self.training.is_on.then(|| self.training.chosen(view).err())?
    }

    pub fn exercise_obstacle(&self, view: &View<'_>, reach: &Reach<'_>) -> Option<Obstacle> {
        if !self.exercise.is_on {
            return None;
        }
        let Some(weapon) = self.exercise.weapon else { return Some(Obstacle::NothingChosen) };
        if !weapons().any(|other| other == weapon) {
            Some(Obstacle::WrongKind)
        } else if view.game.amount(weapon) == 0 {
            Some(Obstacle::NoneLeft)
        } else if !view.is_safe {
            Some(Obstacle::Unprotected)
        } else if !view.is_training && (reach.dummy)(is_far(weapon)).is_none() {
            Some(Obstacle::NoDummy)
        } else {
            None
        }
    }

    /// Of the knife and of the stake.
    pub fn tool_obstacles(&self, view: &View<'_>) -> [Option<Obstacle>; 2] {
        [(self.skins, KNIFE), (self.stakes, STAKE)]
            .map(|(is_on, tool)| (is_on && view.game.amount(tool) == 0).then_some(Obstacle::NoTool))
    }
}
