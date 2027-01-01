// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The forge where things get better by using up other ones.

use super::{ItemTypes, Message, MessageProblem, Messages, Result};
use crate::bytes::Input;

/// What each tier costs. The first number of each pair is the tier.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgePrices {
    /// For each class of things, the gold of a fusion by the tier that they have.
    pub classes: Vec<(u8, Vec<(u8, u64)>)>,
    /// Exalted cores of a transfer, by the tier that is received.
    pub cores: Vec<(u8, u8)>,
    /// Gold of a fusion by convergence, by the tier that they have.
    pub converged_fusions: Vec<(u8, u64)>,
    /// Gold of a transfer by convergence, by the tier that is given.
    pub converged_transfers: Vec<(u8, u64)>,
    /// How many times the limit of dust was raised.
    pub level: u8,
}

/// Things that are alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ForgeThing {
    pub id: u16,
    pub tier: u8,
    pub amount: u16,
}

/// Things that can give their tier, and those that can have it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgePair {
    pub givers: Vec<ForgeThing>,
    pub takers: Vec<ForgeThing>,
}

/// What the character has that the forge takes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgeStock {
    /// Each list has the things that go together.
    pub fusions: Vec<Vec<ForgeThing>>,
    pub converged_fusions: Vec<Vec<ForgeThing>>,
    pub transfers: Vec<ForgePair>,
    pub converged_transfers: Vec<ForgePair>,
    pub level: u8,
}

/// What a fusion gave besides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ForgeLuck {
    #[default]
    None,
    DustKept,
    /// How many were not used up.
    CoresKept(u8),
    GoldKept,
    /// The second thing is still there, one tier lower.
    SecondLower(u16, u8),
    SecondKept(u16, u8),
    SecondHigher(u16, u8),
    TwoTiers(u16, u8),
    /// It did not work, and the second thing is as it was.
    NothingLost(u16, u8),
    DustRefilled,
}

/// What came of a fusion or a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ForgeResult {
    pub is_transfer: bool,
    pub converges: bool,
    pub worked: bool,
    /// A thing and its tier.
    pub before: (u16, u8),
    pub after: (u16, u8),
    pub luck: ForgeLuck,
}

/// Something that was done once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgeDeed {
    /// Seconds since 1970.
    pub at: u32,
    /// 0 is a fusion, 1 a transfer, 2 a conversion, and 3 and 4 the first two by convergence.
    pub kind: u8,
    pub text: String,
    pub was_lucky: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgePast {
    /// From 0.
    pub page: u16,
    pub pages: u16,
    pub deeds: Vec<ForgeDeed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeNews {
    Prices(ForgePrices),
    /// The character stands at the forge, with this.
    Stock(ForgeStock),
    Past(ForgePast),
    Result(ForgeResult),
    Closed,
}

impl Input<'_> {
    fn tier_prices(&mut self) -> Result<Vec<(u8, u64)>> {
        (0..self.u8()?).map(|_| Ok((self.u8()?, self.u64()?))).collect()
    }

    pub(super) fn forge_prices(&mut self) -> Result<Message> {
        let classes = (0..self.u8()?).map(|_| Ok((self.u8()?, self.tier_prices()?))).collect::<Result<_>>()?;
        let cores = (0..self.u8()?).map(|_| Ok((self.u8()?, self.u8()?))).collect::<Result<_>>()?;
        let (converged_fusions, converged_transfers) = (self.tier_prices()?, self.tier_prices()?);
        let prices = ForgePrices { classes, cores, converged_fusions, converged_transfers, level: self.u8()? };
        Ok(told(ForgeNews::Prices(prices)))
    }

    pub(super) fn forge_past(&mut self) -> Result<Message> {
        let (page, pages) = (self.u16()?, self.u16()?);
        let count = self.u8()?;
        let deed = |_| {
            let (at, kind) = (self.u32()?, self.u8()?);
            Ok(ForgeDeed { at, kind, text: self.text()?, was_lucky: self.flag()? })
        };
        let deeds = (0..count).map(deed).collect::<Result<_>>()?;
        Ok(told(ForgeNews::Past(ForgePast { page, pages, deeds })))
    }
}

fn told(news: ForgeNews) -> Message {
    Message::Forge(Box::new(news))
}

impl<T: ItemTypes> Messages<'_, T> {
    fn forge_things(&mut self, count: u16) -> Result<Vec<ForgeThing>> {
        let thing = |_| {
            let (id, tier) = self.tiered()?;
            Ok(ForgeThing { id, tier, amount: self.input.u16()? })
        };
        (0..count).map(thing).collect()
    }

    fn forge_groups(&mut self) -> Result<Vec<Vec<ForgeThing>>> {
        let count = self.input.u16()?;
        let group = |_| {
            let count = self.input.u8()?;
            self.forge_things(count.into())
        };
        (0..count).map(group).collect()
    }

    fn forge_pairs(&mut self) -> Result<Vec<ForgePair>> {
        let count = self.input.u8()?;
        let pair = |_| {
            let count = self.input.u16()?;
            let givers = self.forge_things(count)?;
            let count = self.input.u16()?;
            let input = &mut self.input;
            // Those that take a tier have none yet.
            let taker = |_| Ok(ForgeThing { id: input.u16()?, tier: 0, amount: input.u16()? });
            Ok(ForgePair { givers, takers: (0..count).map(taker).collect::<Result<_>>()? })
        };
        (0..count).map(pair).collect()
    }

    pub(super) fn forge_stock(&mut self) -> Result<Message> {
        let stock = ForgeStock {
            fusions: self.forge_groups()?,
            converged_fusions: self.forge_groups()?,
            transfers: self.forge_pairs()?,
            converged_transfers: self.forge_pairs()?,
            level: self.input.u8()?,
        };
        Ok(told(ForgeNews::Stock(stock)))
    }

    pub(super) fn forge_result(&mut self) -> Result<Message> {
        let is_transfer = match self.input.u8()? {
            0 => false,
            1 => true,
            value => return Err(MessageProblem::Value { what: "the work of the forge", value: value.into() }),
        };
        let (converges, worked) = (self.input.flag()?, self.input.flag()?);
        let (before, after) = (self.tiered()?, self.tiered()?);
        let luck = match self.input.u8()? {
            1 => ForgeLuck::DustKept,
            2 => ForgeLuck::CoresKept(self.input.u8()?),
            3 => ForgeLuck::GoldKept,
            kind @ 4..=8 => {
                let (id, tier) = self.tiered()?;
                match kind {
                    4 => ForgeLuck::SecondLower(id, tier),
                    5 => ForgeLuck::SecondKept(id, tier),
                    6 => ForgeLuck::SecondHigher(id, tier),
                    7 => ForgeLuck::TwoTiers(id, tier),
                    _ => ForgeLuck::NothingLost(id, tier),
                }
            }
            9 => ForgeLuck::DustRefilled,
            _ => ForgeLuck::None,
        };
        let result = ForgeResult { is_transfer, converges, worked, before, after, luck };
        Ok(told(ForgeNews::Result(result)))
    }
}
