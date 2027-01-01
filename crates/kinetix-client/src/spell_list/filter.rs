// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which spells are seen, by what the player turned on and searches for. The list and the archive have the same.

use kinetix_assets::{Spell, SpellGroup};
use kinetix_state::State;

use super::{VOCATIONS, vocation_of};

/// Only the spells of the character, or of its level, or that it learned. At first these are off.
pub const OWN: &str = "own-vocation";
pub const LEVEL: &str = "own-level";
pub const LEARNT: &str = "learnt";
pub const KINDS: [(SpellGroup, &str); 3] =
    [(SpellGroup::Attack, "attack"), (SpellGroup::Healing, "healing"), (SpellGroup::Support, "support")];
/// What the player can turn. The other ones are on at first, and hide something when they are turned off.
pub const FILTERS: [&str; 15] = [
    OWN, "knight", "paladin", "sorcerer", "druid", "monk", "attack", "healing", "support", "instant", "rune", "free",
    "premium", LEVEL, LEARNT,
];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    /// What is searched for, in small letters.
    pub search: String,
    /// The ones that are not as at first.
    pub turned: Vec<&'static str>,
}

impl Filter {
    fn is_on(&self, name: &str) -> bool {
        self.turned.contains(&name) == [OWN, LEVEL, LEARNT].contains(&name)
    }

    /// Each part of the official filter has to let it pass, and one option of a part is enough for that.
    pub fn sees(&self, spell: &Spell, state: &State) -> bool {
        let of_vocation = || {
            let is_own = || vocation_of(state).is_none_or(|own| spell.vocations.contains(&own));
            let is_chosen = |(vocation, name)| spell.vocations.contains(vocation) && self.is_on(name);
            spell.vocations.is_empty()
                || ((!self.is_on(OWN) || is_own())
                    && VOCATIONS.iter().any(|(vocation, name): &(_, &str)| is_chosen((vocation, name))))
        };
        // Of a rune, the kind of what it does. One of another kind is never hidden by these.
        let of_kind = || {
            let rune = spell.rune.as_ref().map(|rune| [rune.group, rune.second_group]);
            let own = rune.unwrap_or([spell.group, spell.second_group]);
            let mut own = KINDS.iter().filter(|(kind, _)| own.contains(kind)).peekable();
            own.peek().is_none() || own.any(|(_, name)| self.is_on(name))
        };
        // The two without a picture are not in the list of the official client either.
        spell.icon.is_some()
            && of_vocation()
            && of_kind()
            && self.is_on(if spell.rune.is_some() { "rune" } else { "instant" })
            && self.is_on(if spell.is_premium { "premium" } else { "free" })
            && (!self.is_on(LEVEL) || spell.level <= state.player().level.into())
            && (!self.is_on(LEARNT) || state.knows(spell.id))
            && (self.is_meant(&spell.name) || self.is_meant(&spell.words))
    }

    /// Each word of the search is somewhere in the text.
    fn is_meant(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.search.split_whitespace().all(|word| text.contains(word))
    }
}
