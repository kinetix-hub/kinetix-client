// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server tells during the game. Messages come one after the other without their sizes, so every one has to
//! be known: after one that is not, there is no way to find where the next begins.

mod later;
mod map;
mod news;
mod things;

#[cfg(test)]
mod tests;

use kinetix_core::{Direction, ItemParts, Position};
use thiserror::Error;

use crate::bytes::{Input, ReadError};
use crate::login::Greeting;

pub use news::{Effect, News, Player, Speech, Trail};
pub use things::{Creature, Item, Kind, Outfit, Podium, Thing};

/// The files of the game, as far as messages need them.
pub trait ItemTypes {
    /// `None` when there is no such item.
    fn parts(&self, item: u16) -> Option<ItemParts>;
}

impl<F: Fn(u16) -> Option<ItemParts>> ItemTypes for F {
    fn parts(&self, item: u16) -> Option<ItemParts> {
        self(item)
    }
}

/// Everything on a tile, from the ground up. Empty when there is no tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub at: Position,
    pub things: Vec<Thing>,
}

/// How a message points to something on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Tile { at: Position, index: u8 },
    Creature(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Said again when the player becomes someone else.
    Greeting(Greeting),
    /// The player is in the world, and the map comes next.
    InWorld,
    /// Everything around the player, who is at the center.
    Map {
        center: Position,
        tiles: Vec<Tile>,
    },
    /// The player went one tile to a side, and this came into view.
    Edge {
        center: Position,
        tiles: Vec<Tile>,
    },
    Tile(Tile),
    Added {
        at: Position,
        index: u8,
        thing: Thing,
    },
    Changed {
        place: Place,
        thing: Thing,
    },
    Turned {
        place: Place,
        creature: u32,
        direction: Direction,
        blocks: bool,
    },
    Removed(Place),
    Moved {
        from: Place,
        to: Position,
    },
    /// The player did not go anywhere and looks to this side.
    StepRefused(Direction),
    Creature {
        id: u32,
        news: News,
    },
    /// Level and color of the light of the world.
    WorldLight {
        level: u8,
        color: u8,
    },
    /// Hour and minute.
    WorldTime(u8, u8),
    Effects(Vec<Effect>),
    EffectEnded {
        at: Position,
        effect: u16,
    },
    Player(Player),
    Speech(Speech),
    /// A text of the game itself. The mode says where and how it is shown.
    Text {
        mode: u8,
        /// Of the guild and the party.
        channel: Option<u16>,
        text: String,
    },
    /// An amount that floats over a tile, and the same said with words.
    Amount {
        mode: u8,
        at: Position,
        amount: u64,
        color: u8,
        text: String,
    },
    Channels(Vec<(u16, String)>),
    ChannelOpened {
        channel: u16,
        name: String,
    },
    ChannelClosed(u16),
    /// Someone came to a channel or left it. The event is 0 when it came and 1 when it left.
    ChannelVisit {
        channel: u16,
        who: String,
        event: u8,
    },
    PrivateOpened(String),
    /// The character left the world.
    Ended(u8),
    /// Read to the end, but no part of the client uses it yet.
    Later(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageProblem {
    #[error("it is not known")]
    Unknown,
    #[error(transparent)]
    Short(#[from] ReadError),
    #[error("the files of the game have no item {0}")]
    NoItem(u16),
    #[error("{what} cannot be {value}")]
    Value { what: &'static str, value: u16 },
    #[error("the map has not come yet")]
    NoMap,
}

/// The session cannot go on after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("message {code:#04x} at byte {at}, after {before:#04x}: {problem}")]
pub struct MessageError {
    pub code: u8,
    /// Where it begins in the package.
    pub at: usize,
    /// The one before it, which may be the one that was read wrong. Zero when it is the first.
    pub before: u8,
    pub problem: MessageProblem,
}

type Result<T> = std::result::Result<T, MessageProblem>;

/// Reads the messages of a session. Some depend on where the player is, which came in others.
#[derive(Debug, Clone, Default)]
pub struct Reader {
    center: Option<Position>,
}

impl Reader {
    /// The messages of a package, in order. After an error there are no more.
    pub fn read<'a, T: ItemTypes>(&'a mut self, package: &'a [u8], types: &'a T) -> Messages<'a, T> {
        Messages { reader: self, input: Input::new(package), size: package.len(), before: 0, types }
    }
}

pub struct Messages<'a, T> {
    reader: &'a mut Reader,
    input: Input<'a>,
    size: usize,
    before: u8,
    types: &'a T,
}

impl<T: ItemTypes> Iterator for Messages<'_, T> {
    type Item = std::result::Result<Message, MessageError>;

    fn next(&mut self) -> Option<Self::Item> {
        let at = self.size - self.input.left().len();
        let code = self.input.u8().ok()?;
        let read = self.message(code).map_err(|problem| {
            self.input = Input::new(&[]);
            MessageError { code, at, before: self.before, problem }
        });
        self.before = code;
        Some(read)
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    fn message(&mut self, code: u8) -> Result<Message> {
        let input = &mut self.input;
        Ok(match code {
            0x0A | 0x0F => Message::InWorld,
            0x17 => Message::Greeting(Greeting::read(input)?),
            0x18 => Message::Ended(input.u8()?),
            0x64 => {
                let center = input.position()?;
                self.reader.center = Some(center);
                Message::Map { center, tiles: self.area(map::Area::whole(center))? }
            }
            0x65..=0x68 => self.edge(code)?,
            0x69 => {
                let at = input.position()?;
                Message::Tile(Tile { at, things: self.tile()?.0 })
            }
            0x6A => {
                let (at, index) = (input.position()?, input.u8()?);
                Message::Added { at, index, thing: self.thing()? }
            }
            0x6B => self.changed()?,
            0x6C => Message::Removed(input.place()?),
            0x6D => Message::Moved { from: input.place()?, to: input.position()? },
            0x82 => Message::WorldLight { level: input.u8()?, color: input.u8()? },
            0x83 => Message::Effects(input.effects()?),
            0x84 => Message::EffectEnded { at: input.position()?, effect: input.u16()? },
            0x8B..=0x93 | 0x95 => return self.creature_news(code),
            0xA0 => Message::Player(input.player()?),
            0xAA => Message::Speech(input.speech()?),
            0xAB => {
                let count = input.u8()?;
                Message::Channels((0..count).map(|_| Ok((input.u16()?, input.text()?))).collect::<Result<_>>()?)
            }
            0xAC | 0xB2 => {
                let opened = Message::ChannelOpened { channel: input.u16()?, name: input.text()? };
                for _present_then_invited in 0..2 {
                    for _ in 0..input.u16()? {
                        input.text()?;
                    }
                }
                opened
            }
            0xAD => Message::PrivateOpened(input.text()?),
            0xB3 => Message::ChannelClosed(input.u16()?),
            0xB4 => input.game_text()?,
            0xF3 => Message::ChannelVisit { channel: input.u16()?, who: input.text()?, event: input.u8()? },
            0xB5 => Message::StepRefused(input.direction()?),
            0xEF => Message::WorldTime(input.u8()?, input.u8()?),
            _ => {
                self.later(code)?;
                Message::Later(code)
            }
        })
    }
}

impl Input<'_> {
    fn position(&mut self) -> Result<Position> {
        let (x, y, z) = (self.u16()?, self.u16()?, self.u8()?);
        match z {
            0..kinetix_core::FLOORS => Ok(Position { x, y, z }),
            _ => Err(MessageProblem::Value { what: "a floor", value: z.into() }),
        }
    }

    fn place(&mut self) -> Result<Place> {
        // No tile is so far to the east.
        const CREATURE: [u8; 2] = [0xFF; 2];
        if self.left().starts_with(&CREATURE) {
            self.u16()?;
            return Ok(Place::Creature(self.u32()?));
        }
        Ok(Place::Tile { at: self.position()?, index: self.u8()? })
    }

    fn direction(&mut self) -> Result<Direction> {
        Ok(match self.u8()? {
            0 => Direction::North,
            1 => Direction::East,
            2 => Direction::South,
            3 => Direction::West,
            value => return Err(MessageProblem::Value { what: "a direction", value: value.into() }),
        })
    }
}
