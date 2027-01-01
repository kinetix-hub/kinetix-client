// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is known of the world on the map of the Cyclopedia.

use kinetix_core::Position;

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// How much of an area the character discovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AreaShare {
    pub area: u16,
    /// What is given for it: nothing with 0, up to all of it with 3.
    pub grade: u8,
    /// In a hundred. More than that when there is nothing to discover there.
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Occurrence {
    #[default]
    Common,
    Rare,
    Varying,
}

/// A creature that lives in a subarea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dweller {
    pub race: u16,
    /// The character already met one.
    pub is_known: bool,
    pub occurrence: Occurrence,
}

/// What the players gave for the creatures of an area to come back sooner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Donated {
    pub area: u16,
    pub is_improved: bool,
    pub gold: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtlasNews {
    /// Every area, the subareas that were discovered and the ones that can be.
    Discovered {
        areas: Vec<AreaShare>,
        done: Vec<u16>,
        left: Vec<u16>,
    },
    Raid {
        at: Position,
        is_on: bool,
    },
    /// How many raids come soon to an area.
    AreaRaids(u16, u8),
    /// The same of a subarea, which come very soon.
    SubareaRaids(u16, u8),
    /// The points of interest of a subarea that the character found.
    Points {
        subarea: u16,
        /// The one that the character is discovering.
        is_current: bool,
        total: u8,
        found: Vec<Position>,
    },
    /// An entrance and the subareas that it leads to.
    Passage {
        at: Position,
        subareas: Vec<u16>,
    },
    /// Who lives in each subarea.
    Creatures(Vec<(u16, Vec<Dweller>)>),
    /// The character met a creature.
    Met {
        race: u16,
        is_known: bool,
    },
    Donations {
        /// What an area needs.
        price: u64,
        areas: Vec<Donated>,
    },
    /// The subarea where the character is, or 0.
    Here(u16),
    /// How much faster the character walks where it discovered everything.
    Speed(u16),
}

impl Input<'_> {
    /// The first kind, a mark of the small map, was already read.
    pub(super) fn atlas(&mut self, kind: u8) -> Result<Message> {
        let news = match kind {
            1 => {
                let areas = self.long(|it| Ok(AreaShare { area: it.u16()?, grade: it.u8()?, percent: it.u8()? }))?;
                let (done, left) = (self.long(|it| Ok(it.u16()?))?, self.long(|it| Ok(it.u16()?))?);
                AtlasNews::Discovered { areas, done, left }
            }
            2 => AtlasNews::Raid { at: self.position()?, is_on: self.u8()? == 0 },
            3 => AtlasNews::AreaRaids(self.u16()?, self.u8()?),
            4 => AtlasNews::SubareaRaids(self.u16()?, self.u8()?),
            5 => {
                let (subarea, is_current, total) = (self.u16()?, self.flag()?, self.u8()?);
                // ASSUMED(15.40): the last number of each point says that it was reached; no other was seen.
                let found = self.short(|it| {
                    let at = it.position()?;
                    it.u8()?;
                    Ok(at)
                })?;
                AtlasNews::Points { subarea, is_current, total, found }
            }
            6 => AtlasNews::Passage { at: self.position()?, subareas: self.short(|it| Ok(it.u16()?))? },
            7 => AtlasNews::Creatures(self.short(|it| Ok((it.u16()?, it.short(Self::dweller)?)))?),
            8 => AtlasNews::Met { race: self.u16()?, is_known: self.flag()? },
            9 => {
                let price = self.u64()?;
                let areas =
                    self.short(|it| Ok(Donated { area: it.u16()?, is_improved: it.flag()?, gold: it.u64()? }))?;
                AtlasNews::Donations { price, areas }
            }
            10 => AtlasNews::Here(self.u16()?),
            11 => AtlasNews::Speed(self.u16()?),
            value => return Err(MessageProblem::Value { what: "the kind of a map message", value: value.into() }),
        };
        Ok(Message::Atlas(news))
    }

    fn dweller(&mut self) -> Result<Dweller> {
        let (race, is_known) = (self.u16()?, self.flag()?);
        let occurrence = match self.u8()? {
            0 => Occurrence::Common,
            1 => Occurrence::Rare,
            _ => Occurrence::Varying,
        };
        Ok(Dweller { race, is_known, occurrence })
    }

    fn short<T>(&mut self, one: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let count = self.u8()?;
        (0..count).map(|_| one(self)).collect()
    }

    fn long<T>(&mut self, one: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let count = self.u16()?;
        (0..count).map(|_| one(self)).collect()
    }
}
