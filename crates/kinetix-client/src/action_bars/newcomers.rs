// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Puts the spells that the character just learned in the bars.

use std::collections::BTreeSet;

use kinetix_assets::Spell;
use kinetix_state::State;
use kinetix_ui::Value;

use super::ActionBars;
use super::board::{Action, Button, OWN, Side, Slot};
use super::view::towards;
use crate::layouts::Layouts;
use crate::stage::Stage;

/// The first bar of each side, then the second ones and then the third ones, as in the official client.
const ORDER: [u8; 9] = [1, 4, 7, 2, 5, 8, 3, 6, 9];

/// The spell that the archive wants in the bars.
const ASSIGNED: &str = "cyclopedia-choice.assigned";

impl ActionBars {
    /// The server tells all the spells at once, whatever the level: what is new is what was not there before and has the
    /// level now. The ones that the character comes with are not new.
    pub(super) fn welcome_spells(&mut self, state: &State, layouts: &Layouts) {
        let level = u32::from(state.player().level);
        let is_usable = |spell: &&Spell| state.knows(spell.id) && spell.level <= level;
        let usable: BTreeSet<_> = self.spells.iter().filter(is_usable).map(|spell| spell.id).collect();
        let Some(known) = &mut self.usable else {
            self.usable = (level > 0).then_some(usable);
            return;
        };
        let news: Vec<_> = usable.difference(known).copied().collect();
        known.extend(&news);
        let is_wanted = self.wanted.inserts;
        for id in news.into_iter().filter(|_| is_wanted) {
            let spells = self.spells.clone();
            let (Some(spell), Some(slot)) = (spells.get(id), self.free_seen()) else { continue };
            if self.has_spell(id) {
                continue;
            }
            self.board.put(slot, Action::say(&spell.words, true, towards(spell).first().copied().unwrap_or_default()));
            if !spell.is_premium || state.standing().has_premium {
                self.news.insert(slot);
            }
            self.is_stale = true;
            self.keep(layouts);
        }
    }

    /// Puts a spell of the archive in the first button that is free. Without one, nothing happens.
    // ASSUMED(15.40): the official client has the same button, and where it puts the spell was not seen.
    pub(super) fn assign_spell(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let Some(id) = stage.number(ASSIGNED) else { return };
        stage.change(ASSIGNED, Value::Nil);
        let spells = self.spells.clone();
        if let (Some(spell), Some(slot)) = (spells.get(id as u16), self.free_seen()) {
            let toward = towards(spell).first().copied().unwrap_or_default();
            self.board.put(slot, Action::say(&spell.words, true, toward));
            self.is_stale = true;
            self.keep(layouts);
        }
    }

    fn has_spell(&self, id: u16) -> bool {
        let casts = |action: &Action| matches!(action, Action::Say { text, .. } if self.spells.find(text).is_some_and(|(spell, _)| spell.id == id));
        self.board.buttons.iter().filter(|((bar, _), _)| *bar != OWN).any(|(_, button)| match button {
            Button::One(action) => casts(action),
            Button::Many(parts) => parts.iter().flatten().any(casts),
        })
    }

    /// The first button on the screen that does nothing, unless its bar is locked.
    fn free_seen(&self) -> Option<Slot> {
        ORDER.into_iter().find_map(|number| {
            let bar = self.seen.get(&Side::of(number))?.bars.iter().find(|bar| bar.number == number)?;
            let mut slots = bar.slots();
            slots.find(|&slot| self.board.button(slot).is_none() && !self.board.is_locked(slot))
        })
    }
}
