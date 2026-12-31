// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Chooses what is done among what the parts want, and waits for the answer of the server before doing more.

use kinetix_assets::Spell;

use crate::healing::Healing;
use crate::view::View;

/// How long the answer of the server may take. A potion that was drunk also makes the next one wait this long.
const ANSWER: u64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doing {
    Cast {
        spell: u16,
        /// What is said, with the name of who gets it.
        words: String,
    },
    /// Uses it on the own character.
    Drink { potion: u16 },
}

impl Doing {
    pub(crate) fn cast(spell: &Spell, on: Option<&str>) -> Self {
        let words = match on {
            // A name with this inside could say something else.
            Some(name) => format!("{} \"{}\"", spell.words, name.replace('"', "")),
            None => spell.words.clone(),
        };
        Self::Cast { spell: spell.id, words }
    }

    fn is_cast(&self) -> bool {
        matches!(self, Self::Cast { .. })
    }
}

/// Something that was asked for, until the server makes it wait.
#[derive(Debug, Clone, Copy)]
struct Asked {
    spell: Option<u16>,
    at: u64,
}

#[derive(Debug, Default)]
pub struct Bot {
    cast: Option<Asked>,
    drunk: Option<Asked>,
}

impl Bot {
    /// What to do now: at most one spell and one potion, the most urgent first.
    pub fn decide(&mut self, healing: &Healing, view: &View<'_>, now: u64) -> Vec<Doing> {
        // Without life there is nobody to help.
        if view.life.0 == 0 || view.life.1 == 0 {
            return Vec::new();
        }
        self.hear(view, now);
        let mut done: Vec<Doing> = Vec::new();
        for doing in healing.suggest(view) {
            let is_waiting = if doing.is_cast() { self.cast.is_some() } else { self.drunk.is_some() };
            if !is_waiting && !done.iter().any(|other| other.is_cast() == doing.is_cast()) {
                done.push(doing);
            }
        }
        done
    }

    /// It really left. What could not leave is decided again.
    pub fn did(&mut self, doing: &Doing, now: u64) {
        match doing {
            Doing::Cast { spell, .. } => self.cast = Some(Asked { spell: Some(*spell), at: now }),
            Doing::Drink { .. } => self.drunk = Some(Asked { spell: None, at: now }),
        }
    }

    /// The server answered when it says that something waits.
    fn hear(&mut self, view: &View<'_>, now: u64) {
        let is_late = |asked: &Asked| now >= asked.at + ANSWER;
        let is_cast = |asked: &Asked| {
            let spell = asked.spell.and_then(|spell| view.game.spell(spell));
            spell.is_none_or(|spell| !view.game.is_ready(spell))
        };
        self.cast = self.cast.filter(|asked| !is_late(asked) && !is_cast(asked));
        self.drunk = self.drunk.filter(|asked| !is_late(asked) && view.game.can_use());
    }

    /// When to decide again even if nothing else happens.
    pub fn wake_at(&self) -> Option<u64> {
        self.cast.into_iter().chain(self.drunk).map(|asked| asked.at + ANSWER).min()
    }
}
