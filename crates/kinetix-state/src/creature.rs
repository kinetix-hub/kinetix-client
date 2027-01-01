// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

use kinetix_core::{Direction, Position};
use kinetix_protocol::{Closeness, Echo, Icon, Kind, News, Outfit};

use crate::Mismatch;

/// Our server never tells about more than 1,300 at a time.
const MOST: usize = 2_000;

/// Someone the server told about. It stays known after leaving the sight, because it comes back only as a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creature {
    pub name: String,
    /// Its mark of a guild.
    pub emblem: u8,
    pub kind: Kind,
    /// In a hundred.
    pub health: u8,
    /// In a hundred. Only told of who is in the party.
    pub mana: u8,
    /// Whether it is in the party and near enough to know its life and mana.
    pub is_near: bool,
    pub direction: Direction,
    pub outfit: Outfit,
    /// Level and color.
    pub light: (u8, u8),
    pub speed: u16,
    pub icons: Vec<Icon>,
    pub echo: Option<Echo>,
    pub skull: u8,
    /// Its mark of the party.
    pub shield: u8,
    /// What is over the head of an NPC.
    pub bubble: u8,
    /// Color of the frame around it, or 0xFF.
    pub frame: u8,
    pub closeness: Closeness,
    pub blocks: bool,
    /// `None` when it is not in sight.
    pub at: Option<Position>,
}

impl Creature {
    /// Whether it is in the party of the player.
    pub fn is_in_party(&self) -> bool {
        /// From a member to a leader who waits for someone to share the experience again.
        const MEMBERS: std::ops::RangeInclusive<u8> = 3..=10;
        MEMBERS.contains(&self.shield)
    }
}

#[derive(Debug, Default)]
pub struct Creatures {
    known: HashMap<u32, Creature>,
}

impl Creatures {
    pub fn get(&self, id: u32) -> Option<&Creature> {
        self.known.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &Creature)> {
        self.known.iter().map(|(id, creature)| (*id, creature))
    }

    pub(crate) fn get_mut(&mut self, id: u32) -> Result<&mut Creature, Mismatch> {
        self.known.get_mut(&id).ok_or(Mismatch::UnknownCreature(id))
    }

    pub(crate) fn forget(&mut self, id: u32) -> Option<Creature> {
        self.known.remove(&id)
    }

    pub(crate) fn all_out_of_sight(&mut self) {
        self.known.values_mut().for_each(|creature| creature.at = None);
    }

    /// Learns everything about a creature but where it is.
    pub(crate) fn learn(&mut self, told: &kinetix_protocol::Creature) -> Result<(), Mismatch> {
        let before = self.known.get(&told.id);
        let (name, emblem) = match (&told.new, before) {
            (Some((name, emblem, _)), _) => (name.clone(), *emblem),
            (None, Some(before)) => (before.name.clone(), before.emblem),
            (None, None) => (String::new(), 0),
        };
        let result = match before {
            None if self.known.len() >= MOST => return Err(Mismatch::TooMany),
            None if told.new.is_none() => Err(Mismatch::UnknownCreature(told.id)),
            _ => Ok(()),
        };
        let creature = Creature {
            name,
            emblem,
            kind: told.kind,
            health: told.health,
            mana: before.map_or(100, |before| before.mana),
            is_near: before.is_some_and(|before| before.is_near),
            direction: told.direction,
            outfit: told.outfit,
            light: told.light,
            speed: told.speed,
            icons: told.icons.clone(),
            echo: told.echo,
            skull: told.skull,
            shield: told.shield,
            bubble: told.bubble,
            frame: told.frame,
            closeness: told.closeness,
            blocks: told.blocks,
            at: before.and_then(|before| before.at),
        };
        self.known.insert(told.id, creature);
        result
    }

    pub(crate) fn change(&mut self, id: u32, news: &News) -> Result<(), Mismatch> {
        let creature = match news {
            News::Whole(told) => return self.learn(told),
            _ => self.get_mut(id)?,
        };
        match *news {
            News::Health(health) => creature.health = health,
            News::Light { level, color } => creature.light = (level, color),
            News::Outfit(outfit) => creature.outfit = outfit,
            News::Speed { now, .. } => creature.speed = now,
            News::Skull(skull) => creature.skull = skull,
            News::Shield(shield) => creature.shield = shield,
            News::Blocks(blocks) => creature.blocks = blocks,
            News::Frame { stays: true, color } => creature.frame = color,
            // Its vocation does not come here.
            News::Kind(Kind::Player(_)) if matches!(creature.kind, Kind::Player(_)) => {}
            News::Kind(kind) => creature.kind = kind,
            News::Mana(mana) => creature.mana = mana,
            News::IsNear(is_near) => creature.is_near = is_near,
            News::Vocation(vocation) if matches!(creature.kind, Kind::Player(_)) => {
                creature.kind = Kind::Player(vocation);
            }
            News::Icons(ref icons) => creature.icons.clone_from(icons),
            News::Echo(echo) => creature.echo = echo,
            News::Frame { .. } | News::Whole(_) | News::Vocation(_) => {}
        }
        Ok(())
    }
}
