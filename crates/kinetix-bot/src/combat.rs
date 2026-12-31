// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Chooses who is attacked, and with which spell or rune.

use kinetix_assets::{Spell, SpellGroup};

use crate::arbiter::Doing;
use crate::areas::{Center, area_of, distance};
use crate::healing::{SpellRow, obstacle_of};
use crate::view::{Field, Monster, Obstacle, View};

/// The runes that hurt at once. The others leave something on the ground, or only slow down.
const RUNES: [u16; 14] = [
    3155,  // sudden death
    3158,  // icicle
    3161,  // avalanche
    3174,  // light magic missile
    3175,  // stone shower
    3179,  // stalagmite
    3182,  // holy missile
    3189,  // fireball
    3191,  // great fireball
    3198,  // heavy magic missile
    3200,  // explosion
    3202,  // thunderstorm
    21351, // light stone shower
    21352, // lightest missile
];
/// Around a monster, for the one that has the most of them.
const CROWD: i32 = 3;

/// Who is attacked next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefers {
    Nearest,
    /// With the least life, and with the most.
    Weakest,
    Strongest,
    /// The one with the most of the others around it.
    Crowded,
}

/// A spell or a rune, by the spell that it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackRow {
    pub is_on: bool,
    pub spell: Option<u16>,
    /// The least mana, in a hundred, that has to be left for it.
    pub mana: u8,
    /// How many it has to hit, when it can hit more than one.
    pub monsters: u32,
}

/// All that the player chose. The rows are in the order in which they are wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combat {
    pub rows: Vec<AttackRow>,
    /// After one row goes the next one, and not the first again.
    pub takes_turns: bool,
    /// Never hits a player that is not in the party.
    pub spares_players: bool,
    /// Whether it chooses who is attacked when nobody is.
    pub targets: bool,
    pub prefers: Prefers,
    /// Kept on. What is below does not matter.
    pub stance: SpellRow,
}

pub fn is_attack(spell: &Spell) -> bool {
    match &spell.rune {
        Some(rune) => RUNES.contains(&rune.id),
        None => spell.group == SpellGroup::Attack,
    }
}

pub fn is_stance(spell: &Spell) -> bool {
    matches!(spell.second_group, SpellGroup::Stance | SpellGroup::Crippling)
}

/// Whether it can hit more than one, so that the number of monsters matters.
pub fn hits_many(spell: &Spell) -> bool {
    !area_of(spell).hits_one()
}

/// Why this character cannot use the rune of a spell.
fn rune_obstacle(spell: &Spell, view: &View<'_>) -> Option<Obstacle> {
    let rune = spell.rune.as_ref()?;
    if !rune.vocations.is_empty() && view.vocation.is_none_or(|own| !rune.vocations.contains(&own)) {
        Some(Obstacle::OtherVocation)
    } else if u32::from(view.level) < spell.level {
        Some(Obstacle::LowLevel)
    } else if view.magic < rune.magic {
        Some(Obstacle::LowMagic)
    } else if view.game.amount(rune.id) == 0 {
        Some(Obstacle::NoneLeft)
    } else {
        None
    }
}

fn chosen<'a>(row: &AttackRow, view: &View<'a>) -> Result<&'a Spell, Obstacle> {
    let spell = view.game.spell(row.spell.ok_or(Obstacle::NothingChosen)?).filter(|spell| is_attack(spell));
    let spell = spell.ok_or(Obstacle::WrongKind)?;
    let obstacle = if spell.rune.is_some() { rune_obstacle(spell, view) } else { obstacle_of(spell, view) };
    obstacle.map_or(Ok(spell), Err)
}

impl AttackRow {
    pub fn obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        self.is_on.then(|| chosen(self, view).err())?
    }
}

impl Combat {
    /// Something of it is on.
    pub fn is_on(&self) -> bool {
        self.targets || self.stance.limit.is_on || self.rows.iter().any(|row| row.is_on)
    }

    pub fn stance_obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        self.stance.limit.is_on.then(|| self.wanted_stance(view).err())?
    }

    fn wanted_stance<'a>(&self, view: &View<'a>) -> Result<&'a Spell, Obstacle> {
        let spell = view.game.spell(self.stance.spell.ok_or(Obstacle::NothingChosen)?);
        let spell = spell.filter(|spell| is_stance(spell)).ok_or(Obstacle::WrongKind)?;
        obstacle_of(spell, view).map_or(Ok(spell), Err)
    }

    /// What would be done now. `last` is the spell of the row that went last, and `rests` are the rows and the monsters
    /// that are left alone for a while.
    pub(crate) fn suggest(&self, view: &View<'_>, last: Option<u16>, rests: &dyn Fn(Rest) -> bool) -> Vec<Doing> {
        let mut wanted = Vec::new();
        wanted.extend(self.keep_stance(view));
        if !view.is_safe
            && let Some(field) = &view.field
        {
            wanted.extend(self.choose_target(field, rests));
            wanted.extend(self.attack(view, field, last, rests));
        }
        wanted
    }

    fn keep_stance(&self, view: &View<'_>) -> Option<Doing> {
        let spell = self.stance.limit.is_on.then(|| self.wanted_stance(view).ok())??;
        (!view.game.is_kept(spell) && view.game.is_ready(spell)).then(|| Doing::cast(spell, None))
    }

    /// Who is attacked stays so until it is gone, also when the player chose it.
    fn choose_target(&self, field: &Field<'_>, rests: &dyn Fn(Rest) -> bool) -> Option<Doing> {
        if !self.targets || field.target.is_some() || !field.can_choose {
            return None;
        }
        let far = |monster: &Monster| distance(field.own, monster.at);
        let around = |monster: &Monster| {
            field.monsters.iter().filter(|other| distance(monster.at, other.at) <= CROWD).count() as i32
        };
        // The lowest wins, and between equals always the same one.
        let order = |monster: &&Monster| {
            let life = i32::from(monster.life);
            let first = match self.prefers {
                Prefers::Nearest => (far(monster), life),
                Prefers::Weakest => (life, far(monster)),
                Prefers::Strongest => (-life, far(monster)),
                Prefers::Crowded => (-around(monster), far(monster)),
            };
            (first, monster.id)
        };
        let can = |monster: &&Monster| monster.is_clear && monster.life > 0 && !rests(Rest::Monster(monster.id));
        field.monsters.iter().filter(can).min_by_key(order).map(|monster| Doing::Attack { creature: monster.id })
    }

    fn attack(
        &self,
        view: &View<'_>,
        field: &Field<'_>,
        last: Option<u16>,
        rests: &dyn Fn(Rest) -> bool,
    ) -> Option<Doing> {
        if field.is_by_hand || (self.spares_players && field.target.is_some_and(|target| !target.is_monster)) {
            return None;
        }
        let after = last.filter(|_| self.takes_turns);
        let after = after.and_then(|last| self.rows.iter().position(|row| row.spell == Some(last)));
        let first = after.map_or(0, |last| last + 1);
        let rows = self.rows.iter().cycle().skip(first).take(self.rows.len());
        rows.filter(|row| row.is_on).find_map(|row| self.use_row(row, view, field, rests))
    }

    fn use_row(
        &self,
        row: &AttackRow,
        view: &View<'_>,
        field: &Field<'_>,
        rests: &dyn Fn(Rest) -> bool,
    ) -> Option<Doing> {
        let spell = chosen(row, view).ok()?;
        let has_mana = u64::from(view.mana.0) * 100 >= u64::from(view.mana.1) * u64::from(row.mana);
        if !has_mana || rests(Rest::Spell(spell.id)) {
            return None;
        }
        let is_ready = if spell.rune.is_some() { view.game.is_rune_ready(spell) } else { view.game.is_ready(spell) };
        if !is_ready {
            return None;
        }
        let area = area_of(spell);
        let target = field.target.filter(|target| target.is_clear);
        let reached = target.filter(|target| distance(field.own, target.at) <= area.range);
        let at = if area.center == Center::Target { reached } else { target }.map(|target| target.at);
        let hit = area.placed(field.own, field.looks, at, spell.can_turn)?;
        if !area.hits_one() {
            if self.spares_players && field.strangers.iter().any(|at| hit.is_on(*at)) {
                return None;
            }
            let count = field.monsters.iter().filter(|monster| hit.is_on(monster.at)).count();
            if count < row.monsters.max(1) as usize {
                return None;
            }
        }
        match &spell.rune {
            Some(rune) => Some(Doing::Throw { spell: spell.id, rune: rune.id, creature: target?.id }),
            None => Some(Doing::Cast {
                spell: spell.id,
                words: spell.words.clone(),
                at_target: at.is_some() && (spell.can_turn || spell.is_aimed),
            }),
        }
    }
}

/// Something that did not work, so it is left alone for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rest {
    Spell(u16),
    Monster(u32),
}
