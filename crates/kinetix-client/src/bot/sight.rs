// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the bot sees, taken from the game as the server told it.

use std::time::Instant;

use kinetix_assets::{Appearances, Flags, Spell, Spells};
use kinetix_bot::{Combat, Field, Friend, Game, Healing, Monster, Target, View, When};
use kinetix_core::Position;
use kinetix_protocol::{Kind, SpellPart};
use kinetix_state::{Creature, State, Thing};

use super::hands::ByHand;
use super::stances::Stances;
use crate::action_bars::Waits;
use crate::character::is_under;
use crate::fight::Fight;
use crate::spell_list::vocation_of;

/// How far who is on the screen can be, to the sides and up and down.
const SCREEN: (i32, i32) = (7, 5);

/// The others around the character that the parts asked for.
#[derive(Default)]
pub struct Crowd {
    pub friends: Vec<Friend>,
    monsters: Vec<Monster>,
    strangers: Vec<Position>,
}

pub struct Sight<'a> {
    pub state: &'a State,
    pub files: &'a Appearances,
    pub spells: &'a Spells,
    pub waits: &'a Waits,
    pub fight: &'a Fight,
    pub stances: &'a Stances,
    pub now: Instant,
    pub is_training: bool,
}

impl Sight<'_> {
    /// The ones on the screen, but not the character.
    fn others(&self) -> impl Iterator<Item = (u32, &Creature, Position)> {
        let center = self.state.map().center();
        let own = self.state.greeting().map(|greeting| greeting.player);
        let is_seen = move |at: Position| {
            let far = |one: u16, other: u16| (i32::from(one) - i32::from(other)).abs();
            center.is_some_and(|center| {
                center.z == at.z && far(center.x, at.x) <= SCREEN.0 && far(center.y, at.y) <= SCREEN.1
            })
        };
        let others = self.state.creatures().iter().filter(move |(id, _)| Some(*id) != own);
        others.filter_map(move |(id, creature)| Some((id, creature, creature.at.filter(|at| is_seen(*at))?)))
    }

    /// Only who matters to what is on is looked for.
    pub fn crowd(&self, healing: &Healing, combat: &Combat, hunts: bool) -> Crowd {
        let mut crowd = Crowd::default();
        let heals = healing.friends.row.limit.is_on;
        let counts = healing.support.row.limit.is_on && matches!(healing.support.when, When::Monsters(_));
        let fights = combat.is_on() || hunts;
        if !heals && !counts && !fights {
            return crowd;
        }
        for (id, other, at) in self.others() {
            match other.kind {
                Kind::Player(_) => {
                    let is_in_party = other.is_in_party();
                    if heals {
                        crowd.friends.push(Friend { name: other.name.clone(), life: other.health, is_in_party });
                    }
                    if !is_in_party {
                        crowd.strangers.push(at);
                    }
                }
                Kind::Monster if counts || fights => {
                    crowd.monsters.push(Monster { id, at, life: other.health, is_clear: self.is_clear(at) });
                }
                _ => {}
            }
        }
        crowd
    }

    // ASSUMED(15.40): the squares on the straight line to it, as our server looks for a way for what is thrown.
    fn is_clear(&self, to: Position) -> bool {
        let Some(from) = self.state.map().center() else { return false };
        let far = (i32::from(to.x) - i32::from(from.x), i32::from(to.y) - i32::from(from.y));
        let steps = far.0.abs().max(far.1.abs());
        (1..steps).all(|step| {
            let part = |far: i32| (f64::from(far * step) / f64::from(steps)).round() as i32;
            let Some(at) = from.moved(part(far.0), part(far.1), 0) else { return false };
            !self.state.map().things(at).iter().any(|thing| match thing {
                Thing::Item(item) => {
                    self.files.object(item.id).is_some_and(|object| object.flags.has(Flags::BLOCKS_SIGHT))
                }
                _ => false,
            })
        })
    }

    fn field<'a>(&self, crowd: &'a Crowd, hands: &ByHand) -> Option<Field<'a>> {
        let creatures = self.state.creatures();
        let own = self.state.map().center()?;
        let target = self.fight.attacked().and_then(|id| Some((id, creatures.get(id)?)));
        let goes = self.fight.tactics().chases && hands.goes();
        Some(Field {
            own,
            looks: creatures.get(self.state.greeting()?.player).map(|own| own.direction).unwrap_or_default(),
            target: target.map(|(id, target)| Target {
                id,
                // Who is out of sight cannot be hit.
                at: target.at.unwrap_or_default(),
                is_clear: target.at.is_some_and(|at| at.z == own.z && self.is_clear(at)),
                is_monster: !matches!(target.kind, Kind::Player(_)),
            }),
            monsters: &crowd.monsters,
            strangers: &crowd.strangers,
            can_choose: self.fight.followed().is_none() && !goes,
            is_by_hand: hands.attacks(),
        })
    }

    pub fn view<'a>(&'a self, crowd: &'a Crowd, hands: &ByHand) -> View<'a> {
        let (player, standing) = (self.state.player(), self.state.standing());
        View {
            life: (player.health, player.most_health),
            mana: (player.mana, player.most_mana),
            shield: player.mana_shield,
            level: player.level,
            magic: u32::from(self.state.skills().magic.level),
            vocation: vocation_of(self.state),
            has_premium: standing.has_premium,
            is_safe: is_under(self.state, "protected"),
            is_hasted: is_under(self.state, "hasted"),
            is_strengthened: is_under(self.state, "strengthened"),
            is_training: self.is_training,
            field: self.field(crowd, hands),
            friends: &crowd.friends,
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

    fn is_rune_ready(&self, spell: &Spell) -> bool {
        let rune = spell.rune.as_ref().map(|rune| (spell, rune));
        self.waits.of_thing(rune).is_none_or(|wait| wait.until <= self.now)
    }

    fn is_kept(&self, spell: &Spell) -> bool {
        self.stances.has(spell)
    }

    fn can_use(&self) -> bool {
        self.waits.of_thing(None).is_none_or(|wait| wait.until <= self.now)
    }

    fn amount(&self, thing: u16) -> u32 {
        self.state.carried(thing, None)
    }
}
