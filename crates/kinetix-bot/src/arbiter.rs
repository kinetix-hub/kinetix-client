// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Chooses what is done among what the parts want, and waits for the answer of the server before doing more.

use kinetix_assets::Spell;

use crate::combat::{Combat, Rest, is_attack};
use crate::healing::Healing;
use crate::hunt::Act;
use crate::routine::{Chore, Chores, Reach, Routine};
use crate::view::View;

/// How long the answer of the server may take. A potion that was drunk also makes the next one wait this long.
const ANSWER: u64 = 1_000;
/// A monster that the server gives back sooner than this cannot be attacked.
const GIVEN_BACK: u64 = 1_500;
/// How long what did not work is left alone, and after how many times in a row for a spell.
const REST: u64 = 5_000;
const REFUSALS: u32 = 3;
/// How long who was let go is left alone.
const SPARED: u64 = 15_000;
/// More than the screen has of monsters that cannot be reached.
const MOST_RESTING: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doing {
    Cast {
        spell: u16,
        /// What is said, with the name of who gets it.
        words: String,
        /// Turned to who is attacked, or cast on it.
        at_target: bool,
    },
    /// Uses it on the own character.
    Drink {
        potion: u16,
    },
    /// Uses a rune on who is attacked.
    Throw {
        spell: u16,
        rune: u16,
        creature: u32,
    },
    Attack {
        creature: u32,
    },
    /// Because of the hunt, which knows by itself whether it worked.
    Act(Act),
    /// Because of the routine.
    Chore(Chore),
}

/// What is done only once at a time. The server lets the kinds go together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Help,
    Hit,
    Use,
    Target,
}

impl Doing {
    pub(crate) fn cast(spell: &Spell, on: Option<&str>) -> Self {
        let words = match on {
            // A name with this inside could say something else.
            Some(name) => format!("{} \"{}\"", spell.words, name.replace('"', "")),
            None => spell.words.clone(),
        };
        Self::Cast { spell: spell.id, words, at_target: false }
    }

    fn kinds(&self, view: &View<'_>) -> &'static [Kind] {
        match self {
            Self::Cast { spell, .. } if view.game.spell(*spell).is_some_and(is_attack) => &[Kind::Hit],
            Self::Cast { .. } => &[Kind::Help],
            Self::Drink { .. } => &[Kind::Use],
            // A rune is used as a potion is, and hits as a spell does.
            Self::Throw { .. } => &[Kind::Use, Kind::Hit],
            Self::Attack { .. } => &[Kind::Target],
            Self::Act(_) | Self::Chore(_) => &[],
        }
    }
}

#[derive(Debug, Default)]
pub struct Bot {
    /// What was asked for, until the server makes it wait. One of each kind.
    asked: Vec<(Doing, u64)>,
    /// The attack that went last.
    last: Option<u16>,
    /// The last monster that was chosen.
    chosen: Option<(u32, u64)>,
    refused: Vec<(u16, u32)>,
    resting: Vec<(Rest, u64)>,
    chores: Chores,
}

impl Bot {
    /// What to do now: at most one of each kind, the most urgent first.
    pub fn decide(&mut self, healing: &Healing, combat: &Combat, view: &View<'_>, now: u64) -> Vec<Doing> {
        // Without life there is nobody to help.
        if view.life.0 == 0 || view.life.1 == 0 {
            return Vec::new();
        }
        self.hear(view, now);
        let rests = |rest: Rest| self.resting.iter().any(|(other, _)| *other == rest);
        let mut wanted = healing.suggest(view);
        if !view.is_training {
            wanted.extend(combat.suggest(view, self.last, &rests));
        }
        let mut taken: Vec<Kind> = self.asked.iter().flat_map(|(doing, _)| doing.kinds(view)).copied().collect();
        let mut done = Vec::new();
        for doing in wanted {
            let kinds = doing.kinds(view);
            if !kinds.iter().any(|kind| taken.contains(kind)) {
                taken.extend(kinds);
                done.push(doing);
            }
        }
        done
    }

    /// Follows what is beside the character. True while it should not walk away.
    pub fn stays(&mut self, routine: &Routine, view: &View<'_>, reach: &Reach<'_>, now: u64) -> bool {
        self.chores.follow(routine, view, reach, now)
    }

    /// What comes after all the rest, when nothing of it was chosen nor waits for an answer.
    pub fn idle(&mut self, routine: &Routine, view: &View<'_>, reach: &Reach<'_>, now: u64) -> Option<Doing> {
        let is_busy = self.asked.iter().any(|(doing, _)| !doing.kinds(view).contains(&Kind::Target));
        if is_busy || view.life.0 == 0 {
            return None;
        }
        self.chores.suggest(routine, view, reach, now)
    }

    /// It really left. What could not leave is decided again.
    pub fn did(&mut self, doing: &Doing, now: u64) {
        if let Doing::Attack { creature } = doing {
            self.chosen = Some((*creature, now));
        }
        if let Doing::Chore(chore) = doing {
            return self.chores.did(chore, now);
        }
        self.asked.push((doing.clone(), now));
    }

    /// The server answered when it says that something waits.
    fn hear(&mut self, view: &View<'_>, now: u64) {
        self.resting.retain(|(_, until)| now < *until);
        let waits = |spell: u16| view.game.spell(spell).is_none_or(|spell| !view.game.is_ready(spell));
        for (doing, at) in std::mem::take(&mut self.asked) {
            let is_done = match &doing {
                Doing::Cast { spell, .. } => waits(*spell),
                Doing::Drink { .. } => !view.game.can_use(),
                Doing::Throw { spell, .. } => {
                    view.game.spell(*spell).is_none_or(|spell| !view.game.is_rune_ready(spell))
                }
                // Who is attacked is known as soon as it is asked for.
                Doing::Attack { .. } | Doing::Act(_) | Doing::Chore(_) => true,
            };
            let is_late = now >= at + ANSWER;
            if let Doing::Cast { spell, .. } | Doing::Throw { spell, .. } = &doing
                && (is_done || is_late)
                && view.game.spell(*spell).is_some_and(is_attack)
            {
                self.answered(*spell, is_done, now);
            }
            if !is_done && !is_late {
                self.asked.push((doing, at));
            }
        }
        let target = view.field.as_ref().and_then(|field| field.target).map(|target| target.id);
        if let Some((monster, at)) = self.chosen
            && target != Some(monster)
        {
            if now < at + GIVEN_BACK {
                self.rest(Rest::Monster(monster), now);
            }
            self.chosen = None;
        }
    }

    fn answered(&mut self, spell: u16, is_done: bool, now: u64) {
        let before = self.refused.iter().find(|(other, _)| *other == spell).map_or(0, |(_, count)| *count);
        self.refused.retain(|(other, _)| *other != spell);
        if is_done {
            self.last = Some(spell);
        } else if before + 1 >= REFUSALS {
            self.rest(Rest::Spell(spell), now);
        } else {
            self.refused.push((spell, before + 1));
        }
    }

    fn rest(&mut self, what: Rest, now: u64) {
        self.rest_until(what, now + REST);
    }

    /// This monster cannot be reached.
    pub fn spare(&mut self, creature: u32, now: u64) {
        self.rest_until(Rest::Monster(creature), now + SPARED);
    }

    pub fn is_spared(&self, creature: u32) -> bool {
        self.resting.iter().any(|(rest, _)| *rest == Rest::Monster(creature))
    }

    fn rest_until(&mut self, what: Rest, until: u64) {
        if self.resting.len() < MOST_RESTING {
            self.resting.push((what, until));
        }
    }

    /// When to decide again even if nothing else happens.
    pub fn wake_at(&self, now: u64) -> Option<u64> {
        let answers = self.asked.iter().map(|(_, at)| at + ANSWER);
        answers.chain(self.resting.iter().map(|(_, until)| *until)).chain(self.chores.wake_at(now)).min()
    }
}
