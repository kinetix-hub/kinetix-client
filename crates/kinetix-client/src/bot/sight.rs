// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the bot sees, taken from the game as the server told it.

use std::time::Instant;

use kinetix_assets::{Spell, Spells};
use kinetix_bot::{Friend, Game, Healing, View, When};
use kinetix_core::Position;
use kinetix_protocol::{Kind, SpellPart};
use kinetix_state::{Creature, State};

use crate::action_bars::Waits;
use crate::character::is_under;
use crate::spell_list::vocation_of;

/// How far a monster is when it counts, in steps.
const NEAR: i32 = 3;
/// How far who is on the screen can be, to the sides and up and down.
const SCREEN: (i32, i32) = (7, 5);

pub struct Sight<'a> {
    pub state: &'a State,
    pub spells: &'a Spells,
    pub waits: &'a Waits,
    pub now: Instant,
}

impl Sight<'_> {
    /// The ones in sight of the character, with how far they are.
    fn others(&self) -> impl Iterator<Item = (&Creature, (i32, i32))> {
        let center = self.state.map().center();
        let own = self.state.greeting().map(|greeting| greeting.player);
        let far = move |at: Position| {
            let center = center.filter(|center| center.z == at.z)?;
            let far = |one: u16, other: u16| (i32::from(one) - i32::from(other)).abs();
            Some((far(center.x, at.x), far(center.y, at.y)))
        };
        let others = self.state.creatures().iter().filter(move |(id, _)| Some(*id) != own);
        others.filter_map(move |(_, creature)| Some((creature, far(creature.at?)?)))
    }

    /// Only looked for when someone is healed.
    pub fn friends(&self, healing: &Healing) -> Vec<Friend> {
        if !healing.friends.row.limit.is_on {
            return Vec::new();
        }
        let is_seen = |(x, y): (i32, i32)| x <= SCREEN.0 && y <= SCREEN.1;
        let players = self.others().filter(|(other, far)| matches!(other.kind, Kind::Player(_)) && is_seen(*far));
        let friend = |(other, _): (&Creature, _)| Friend {
            name: other.name.clone(),
            life: other.health,
            is_in_party: other.is_in_party(),
        };
        players.map(friend).collect()
    }

    fn monsters(&self) -> u32 {
        let is_near = |(other, (x, y)): &(&Creature, (i32, i32))| other.kind == Kind::Monster && *x.max(y) <= NEAR;
        self.others().filter(is_near).count() as u32
    }

    pub fn view<'a>(&'a self, friends: &'a [Friend], healing: &Healing) -> View<'a> {
        let (player, standing) = (self.state.player(), self.state.standing());
        let counts = healing.support.row.limit.is_on && matches!(healing.support.when, When::Monsters(_));
        View {
            life: (player.health, player.most_health),
            mana: (player.mana, player.most_mana),
            shield: player.mana_shield,
            level: player.level,
            vocation: vocation_of(self.state),
            has_premium: standing.has_premium,
            is_safe: is_under(self.state, "protected"),
            is_hasted: is_under(self.state, "hasted"),
            is_strengthened: is_under(self.state, "strengthened"),
            monsters: if counts { self.monsters() } else { 0 },
            friends,
            game: self,
        }
    }

    /// When something that waits no longer does.
    pub fn next(&self) -> Option<Instant> {
        self.waits.next_end(self.now)
    }
}

impl Game for Sight<'_> {
    fn spell(&self, id: u16) -> Option<&Spell> {
        self.spells.get(id)
    }

    fn spell_of(&self, words: &str) -> Option<&Spell> {
        self.spells.iter().find(|spell| spell.words == words)
    }

    fn knows(&self, spell: &Spell) -> bool {
        self.state.knows(spell.id)
    }

    fn mana_of(&self, spell: &Spell) -> i64 {
        i64::from(spell.mana) + self.state.change_of(spell.id, SpellPart::Mana)
    }

    fn is_ready(&self, spell: &Spell) -> bool {
        self.waits.of_spell(spell).is_none_or(|wait| wait.until <= self.now)
    }

    fn can_use(&self) -> bool {
        self.waits.of_thing(None).is_none_or(|wait| wait.until <= self.now)
    }

    fn amount(&self, thing: u16) -> u32 {
        self.state.carried(thing, None)
    }
}
