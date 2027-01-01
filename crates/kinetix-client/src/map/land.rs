// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_assets::Flags;
use kinetix_core::{Direction, Position};
use kinetix_protocol::Outfit;
use kinetix_state::Thing;

use crate::effects::{Missile, Passing};
use crate::fight::Lit;
use crate::game::Game;

/// Where the pieces of the map come from: the server, or a file of the proofs.
pub trait Land {
    /// Who the picture is around, and how many pixels away from that tile. `None` while there is no map.
    fn camera(&self) -> Option<(Position, (f32, f32))>;

    /// How strong the light of the day is, and the number of its color.
    fn daylight(&self) -> (u8, u8);

    /// In how many milliseconds it changes by itself, whatever is on it.
    fn next_change(&self) -> Option<u32> {
        None
    }

    /// The tile that the pointer is over, if it is marked.
    fn marked(&self) -> Option<Position> {
        None
    }

    /// What flies over it.
    fn missiles(&self) -> &[Missile] {
        &[]
    }

    /// Puts what is on a tile in `contents`, which comes empty.
    fn read(&self, at: Position, contents: &mut Contents);
}

/// What is on a tile, in the order it is drawn.
#[derive(Default)]
pub struct Contents {
    pub items: Vec<Item>,
    pub creatures: Vec<Creature>,
    pub effects: Vec<Passing>,
}

impl Contents {
    pub fn clear(&mut self) {
        self.items.clear();
        self.creatures.clear();
        self.effects.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub id: u16,
    /// How many there are, or which liquid.
    pub amount: u8,
    /// The pointer is over it.
    pub is_lit: bool,
    /// It has something for the player to take.
    pub has_loot: bool,
    /// What it shows, if it is a podium.
    pub podium: Option<Podium>,
}

/// What a podium shows on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Podium {
    pub outfit: Outfit,
    pub direction: Direction,
    /// The podium itself can be seen.
    pub is_seen: bool,
}

impl Podium {
    /// Who stands on it. Without the outfit of a player, only the mount is there.
    pub fn who(self) -> Option<Creature> {
        let outfit = self.outfit;
        let is_mount = outfit.look == 0 && outfit.item == 0;
        let worn = Creature::wearing(outfit, self.direction);
        let who = if is_mount {
            Creature { outfit: outfit.mount, colors: outfit.mount_colors, addons: 0, mount: 0, ..worn }
        } else {
            worn
        };
        (who.outfit != 0 || who.item != 0).then_some(who)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Creature {
    /// Zero for who is only in a file.
    pub id: u32,
    /// Zero for who looks like an item.
    pub outfit: u16,
    pub item: u16,
    /// Head, body, legs and feet.
    pub colors: [u8; 4],
    /// One bit for each of the two.
    pub addons: u8,
    /// Zero for who walks.
    pub mount: u16,
    pub mount_colors: [u8; 4],
    /// Tiles that its light reaches, and the number of the color.
    pub light: (u8, u8),
    pub direction: Direction,
    /// Pixels from the tile.
    pub offset: (f32, f32),
    /// For how long the feet are moving, and how long a step takes. `None` when it stands still.
    pub feet: Option<(u64, u64)>,
    /// Around it, from outside.
    pub frames: [Option<[u8; 3]>; 3],
    /// The color over it.
    pub lit: Option<Lit>,
    /// The player, who can turn at any moment.
    pub is_own: bool,
}

impl Creature {
    fn wearing(outfit: Outfit, direction: Direction) -> Self {
        Self {
            outfit: outfit.look,
            item: outfit.item,
            colors: outfit.colors,
            addons: outfit.addons,
            mount: outfit.mount,
            mount_colors: outfit.mount_colors,
            direction,
            ..Self::default()
        }
    }
}

impl Land for Game {
    fn camera(&self) -> Option<(Position, (f32, f32))> {
        let center = self.state.map().center()?;
        let own = self.own().and_then(|own| self.walking.get(&own)).filter(|own| own.to.z == center.z);
        Some(own.map_or((center, (0.0, 0.0)), |own| (own.to, own.left)))
    }

    fn daylight(&self) -> (u8, u8) {
        self.state.world_light()
    }

    fn next_change(&self) -> Option<u32> {
        self.fight.next_change(self.now()).into_iter().chain(self.effects.next_change()).min()
    }

    fn marked(&self) -> Option<Position> {
        self.fight.marked().map(|mark| mark.at)
    }

    fn read(&self, at: Position, contents: &mut Contents) {
        let mut loose = 0;
        let lit = self.fight.marked().filter(|mark| mark.at == at).and_then(|mark| mark.item).map(usize::from);
        for (index, thing) in self.state.map().things(at).iter().enumerate() {
            match thing {
                Thing::Item(item) => {
                    let object = self.appearances.object(item.id);
                    contents.items.push(Item {
                        id: item.id,
                        amount: item.amount,
                        is_lit: lit == Some(index),
                        has_loot: item.has_loot,
                        podium: item.podium.as_ref().map(|podium| Podium {
                            outfit: podium.outfit,
                            direction: podium.direction,
                            is_seen: podium.shown,
                        }),
                    });
                    loose += usize::from(!object.is_some_and(|object| object.flags.has(Flags::BELOW_CREATURES)));
                }
                Thing::Creature(id) => {
                    if !self.walking.contains_key(id) {
                        contents.creatures.extend(self.creature(*id));
                    }
                }
            }
        }
        // The server tells first the one that is on top of the others.
        let first = contents.items.len() - loose;
        if let Some(loose) = contents.items.get_mut(first..) {
            loose.reverse();
        }
        let first = self.walking_at.partition_point(|(tile, _)| *tile < at);
        let here = self.walking_at.iter().skip(first).take_while(|(tile, _)| *tile == at);
        contents.creatures.extend(here.filter_map(|(_, id)| self.creature(*id)));
        contents.effects.extend(self.effects.at(at));
    }

    fn missiles(&self) -> &[Missile] {
        self.effects.missiles()
    }
}

impl Game {
    fn creature(&self, id: u32) -> Option<Creature> {
        let creature = self.state.creatures().get(id)?;
        let walking = self.walking.get(&id);
        let direction = walking.map_or(creature.direction, |walking| walking.way.facing());
        Some(Creature {
            id,
            light: creature.light,
            offset: walking.map_or((0.0, 0.0), |walking| walking.offset),
            feet: walking.map(|walking| walking.feet),
            frames: self.fight.frames_on_map(id, creature.frame, self.now()),
            lit: self.fight.lit(id),
            is_own: self.own() == Some(id),
            ..Creature::wearing(creature.outfit, direction)
        })
    }
}

#[cfg(test)]
mod tests;
