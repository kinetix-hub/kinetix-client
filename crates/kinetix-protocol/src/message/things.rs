// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{Direction, ItemParts};

use super::{Closeness, ItemTypes, Message, MessageProblem, Messages, Result};
use crate::bytes::Input;

/// Numbers that come where the number of an item would, for creatures.
const NEW: u16 = 0x61;
const KNOWN: u16 = 0x62;
const TURNED: u16 = 0x63;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outfit {
    /// Zero when it looks like an item, or like nothing.
    pub look: u16,
    pub item: u16,
    /// Head, body, legs and feet.
    pub colors: [u8; 4],
    pub addons: u8,
    pub mount: u16,
    pub mount_colors: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Podium {
    pub outfit: Outfit,
    pub direction: Direction,
    /// Whether the podium itself is seen.
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    pub id: u16,
    /// How many there are, or which liquid. Zero for items that have neither.
    pub amount: u8,
    pub tier: u8,
    /// Seconds or charges left, and whether it was never used.
    pub left: Option<(u32, bool)>,
    /// What is packed in it, or zero.
    pub packed: u16,
    /// Of a container: the kinds of loot that go to it and the kinds that are taken from it, one bit for each.
    pub gathers: u32,
    pub gives: u32,
    /// A corpse with something for this player.
    pub has_loot: bool,
    pub podium: Option<Box<Podium>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Its vocation.
    Player(u8),
    Monster,
    Npc,
    /// Serves this player.
    Servant(u32),
    /// Serves another player.
    ServantOfOther,
}

/// A small picture beside the name of a creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Icon {
    /// From 1, in the images of its group.
    pub picture: u8,
    /// 0 for missions and 1 for what changed in the creature.
    pub group: u8,
    /// Written beside it, unless it is zero.
    pub count: u16,
}

/// What an echo made of a monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Warden,
    /// Stronger because of one.
    Empowered,
}

/// A creature described from the beginning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creature {
    pub id: u32,
    /// Only for one the client does not know: its name, its mark of a guild and who it takes the place of, or zero.
    pub new: Option<(String, u8, u32)>,
    pub kind: Kind,
    pub health: u8,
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
    /// Whether the player cannot go through it.
    pub blocks: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Thing {
    Item(Item),
    Creature(Box<Creature>),
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn thing(&mut self) -> Result<Thing> {
        let id = self.input.u16()?;
        match id {
            NEW | KNOWN => Ok(Thing::Creature(Box::new(self.input.creature(id)?))),
            _ => Ok(Thing::Item(self.item_of(id)?)),
        }
    }

    pub(super) fn changed(&mut self) -> Result<Message> {
        let place = self.input.place()?;
        let input = &mut self.input;
        if input.clone().u16()? != TURNED {
            return Ok(Message::Changed { place, thing: self.thing()? });
        }
        input.u16()?;
        Ok(Message::Turned { place, creature: input.u32()?, direction: input.direction()?, blocks: input.flag()? })
    }

    pub(super) fn trade_offer(&mut self, is_theirs: bool) -> Result<Message> {
        let name = self.input.text()?;
        let items = (0..self.input.u8()?).map(|_| self.item()).collect::<Result<_>>()?;
        Ok(Message::TradeOffer { is_theirs, name, items })
    }

    pub(super) fn item(&mut self) -> Result<Item> {
        let id = self.input.u16()?;
        self.item_of(id)
    }

    fn item_of(&mut self, id: u16) -> Result<Item> {
        let parts = self.types.parts(id).ok_or(MessageProblem::NoItem(id))?;
        let input = &mut self.input;
        let mut item = Item { id, ..Item::default() };
        if parts.has(ItemParts::AMOUNT) {
            item.amount = input.u8()?;
        }
        if parts.has(ItemParts::CONTAINER) {
            // What it is used for: kinds of loot, how much is inside and kinds taken from it.
            let marks = input.u8()?;
            let mut read = |mark| if marks & mark != 0 { input.u32() } else { Ok(0) };
            item.gathers = read(1)?;
            read(2)?;
            item.gives = read(8)?;
            item.has_loot = marks & 4 != 0;
        }
        if parts.has(ItemParts::PODIUM) {
            let (outfit, direction) = (input.outfit()?, input.direction()?);
            item.podium = Some(Box::new(Podium { outfit, direction, shown: input.flag()? }));
        }
        if parts.has(ItemParts::TIER) {
            item.tier = input.u8()?;
        }
        for part in [ItemParts::TIME, ItemParts::CHARGES] {
            if parts.has(part) {
                item.left = Some((input.u32()?, input.flag()?));
            }
        }
        if parts.has(ItemParts::PACKED) {
            item.packed = input.u16()?;
        }
        Ok(item)
    }
}

impl Input<'_> {
    pub(super) fn creature(&mut self, how: u16) -> Result<Creature> {
        let forget = if how == NEW { self.u32()? } else { 0 };
        let id = self.u32()?;
        let name = if how == NEW {
            // Said again below, for the known ones too.
            self.kind_code()?;
            Some(self.text()?)
        } else {
            None
        };
        let (health, direction, outfit) = (self.u8()?, self.direction()?, self.outfit()?);
        let light = (self.u8()?, self.u8()?);
        let speed = self.u16()?;
        let (icons, echo) = (self.icons()?, self.echo()?);
        let (skull, shield) = (self.u8()?, self.u8()?);
        let new = match name {
            Some(name) => Some((name, self.u8()?, forget)),
            None => None,
        };
        let kind = match self.kind_code()? {
            Kind::Player(_) => Kind::Player(self.u8()?),
            other => other,
        };
        let (bubble, frame) = (self.u8()?, self.u8()?);
        let closeness = self.closeness()?;
        let blocks = self.flag()?;
        Ok(Creature {
            id,
            new,
            kind,
            health,
            direction,
            outfit,
            light,
            speed,
            icons,
            echo,
            skull,
            shield,
            bubble,
            frame,
            closeness,
            blocks,
        })
    }

    /// The vocation of a player does not come here.
    pub(super) fn kind_code(&mut self) -> Result<Kind> {
        Ok(match self.u8()? {
            0 => Kind::Player(0),
            1 => Kind::Monster,
            2 => Kind::Npc,
            3 => Kind::Servant(self.u32()?),
            4 => Kind::ServantOfOther,
            value => return Err(MessageProblem::Value { what: "the kind of a creature", value: value.into() }),
        })
    }

    pub(super) fn icons(&mut self) -> Result<Vec<Icon>> {
        let mut icons = Vec::new();
        for _ in 0..self.u8()? {
            icons.push(Icon { picture: self.u8()?, group: self.u8()?, count: self.u16()? });
            // One more mark, which our server never sets.
            self.u8()?;
        }
        Ok(icons)
    }

    /// The first one that is known, when there are many.
    pub(super) fn echo(&mut self) -> Result<Option<Echo>> {
        let count = self.u8()?;
        let marks = self.take(count.into())?;
        Ok(marks.iter().find_map(|mark| match mark {
            0 => Some(Echo::Warden),
            1 => Some(Echo::Empowered),
            _ => None,
        }))
    }

    pub(super) fn colors(&mut self) -> Result<[u8; 4]> {
        Ok([self.u8()?, self.u8()?, self.u8()?, self.u8()?])
    }

    /// Without a mount.
    pub(super) fn figure(&mut self) -> Result<Outfit> {
        let look = self.u16()?;
        if look == 0 {
            return Ok(Outfit { item: self.u16()?, ..Outfit::default() });
        }
        Ok(Outfit { look, colors: self.colors()?, addons: self.u8()?, ..Outfit::default() })
    }

    pub(super) fn outfit(&mut self) -> Result<Outfit> {
        let mut outfit = self.figure()?;
        outfit.mount = self.u16()?;
        if outfit.mount != 0 {
            outfit.mount_colors = self.colors()?;
        }
        Ok(outfit)
    }
}
