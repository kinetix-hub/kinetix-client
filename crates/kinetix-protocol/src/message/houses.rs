// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the houses of the world are, as the Cyclopedia shows them.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// What the account has and may have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HouseLimits {
    /// Until when it cannot have another one, in seconds since 1970. 0 when it can.
    pub debt_until: u32,
    // ASSUMED(15.40): which number is which comes from the texts that the official client writes with each one.
    /// In this world, in all of them, and the ones for guilds.
    pub has: [u8; 3],
    pub most: [u8; 3],
    /// Of the character.
    pub own: Vec<u32>,
    pub auctioned: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestBid {
    pub by: String,
    /// In seconds since 1970, as every other moment of a house.
    pub ends_at: u32,
    pub price: u64,
}

/// Who lives there. What the owner cannot do comes with a number that is not 0, which says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tenancy {
    pub owner: String,
    pub paid_until: u32,
    /// Why not to leave it and why not to give it, when it is of the character.
    pub own: Option<(u8, u8)>,
}

/// What the owner is about to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HousePlans {
    Stay,
    Leave {
        date: u32,
        /// Why not to keep it, when it is of the character.
        refusal: Option<u8>,
    },
    Transfer {
        date: u32,
        to: String,
        price: u64,
        // ASSUMED(15.40): the official client gives this flag no name. It is all that would not be known without it.
        is_accepted: bool,
        /// Why not to accept it and why not to refuse it, when it is for the character.
        offered: Option<(u8, u8)>,
        /// Why not to give it up, when it is of the character.
        refusal: Option<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HouseState {
    Auctioned {
        best: Option<BestBid>,
        /// The most that the character would pay, when the best bid is its own.
        limit: Option<u64>,
        /// Why the character cannot bid.
        refusal: u8,
    },
    Empty,
    Rented(Tenancy, HousePlans),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseListing {
    pub house: u32,
    /// Not while it is being renewed.
    pub is_rentable: bool,
    pub state: HouseState,
}

/// What came of something that the character did with a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HouseOutcome {
    pub house: u32,
    /// The number of what was asked for.
    pub action: u8,
    /// 0 when it was done.
    pub refusal: u8,
    /// Someone would pay more.
    pub is_outbid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HouseNews {
    Limits(HouseLimits),
    /// Only the houses that were asked for.
    Listed(Vec<HouseListing>),
    Done(HouseOutcome),
}

impl Input<'_> {
    pub(super) fn houses(&mut self, code: u8) -> Result<Message> {
        Ok(Message::Houses(Box::new(match code {
            0xC3 => {
                let (house, action, refusal) = (self.u32()?, self.u8()?, self.u8()?);
                let is_outbid = action == 1 && refusal == 0 && self.flag()?;
                HouseNews::Done(HouseOutcome { house, action, refusal, is_outbid })
            }
            0xC6 => {
                let debt_until = self.u32()?;
                let has = [self.u8()?, self.u8()?, self.u8()?];
                let most = [self.u8()?, self.u8()?, self.u8()?];
                let count = self.u8()?;
                let own = (0..count).map(|_| Ok(self.u32()?)).collect::<Result<_>>()?;
                let count = self.u16()?;
                let auctioned = (0..count).map(|_| Ok(self.u32()?)).collect::<Result<_>>()?;
                HouseNews::Limits(HouseLimits { debt_until, has, most, own, auctioned })
            }
            _ => {
                let count = self.u16()?;
                HouseNews::Listed((0..count).map(|_| self.house()).collect::<Result<_>>()?)
            }
        })))
    }

    fn house(&mut self) -> Result<HouseListing> {
        let (house, is_rentable) = (self.u32()?, self.flag()?);
        let state = match self.u8()? {
            0 => {
                let by = self.text()?;
                let (is_own, refusal) = (self.flag()?, self.u8()?);
                let best =
                    if by.is_empty() { None } else { Some(BestBid { by, ends_at: self.u32()?, price: self.u64()? }) };
                let limit = if is_own { Some(self.u64()?) } else { None };
                HouseState::Auctioned { best, limit, refusal }
            }
            1 => HouseState::Empty,
            state @ 2..=4 => {
                let (owner, paid_until) = (self.text()?, self.u32()?);
                let own = self.reasons()?;
                let plans = match state {
                    3 => {
                        let (date, to) = (self.u32()?, self.text()?);
                        let (is_accepted, price) = (self.flag()?, self.u64()?);
                        let offered = self.reasons()?;
                        let refusal = own.map(|_| self.u8()).transpose()?;
                        HousePlans::Transfer { date, to, price, is_accepted, offered, refusal }
                    }
                    4 => HousePlans::Leave { date: self.u32()?, refusal: own.map(|_| self.u8()).transpose()? },
                    _ => HousePlans::Stay,
                };
                HouseState::Rented(Tenancy { owner, paid_until, own }, plans)
            }
            value => return Err(MessageProblem::Value { what: "the state of a house", value: value.into() }),
        };
        Ok(HouseListing { house, is_rentable, state })
    }

    /// Two numbers that only come to who they are about.
    fn reasons(&mut self) -> Result<Option<(u8, u8)>> {
        Ok(if self.flag()? { Some((self.u8()?, self.u8()?)) } else { None })
    }
}
