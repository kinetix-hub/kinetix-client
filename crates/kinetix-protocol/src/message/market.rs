// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The market: what the character could sell, the offers and what is told of each kind of thing.

use super::{ItemTypes, Message, MessageProblem, Messages, Result};
use crate::bytes::Input;

/// How many texts tell about a kind of thing.
pub const MARKET_TEXTS: usize = 26;

/// How an offer is known: when it ends, or ended, in seconds since 1970, and a number among those of the same second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OfferId {
    pub time: u32,
    pub number: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OfferEnd {
    #[default]
    Active,
    Cancelled,
    Expired,
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offer {
    pub id: OfferId,
    pub item: u16,
    pub tier: u8,
    pub amount: u16,
    /// Of each one.
    pub price: u64,
    /// Only said in the offers of one kind of thing.
    pub by: String,
    /// Only said in the history.
    pub end: OfferEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferPage {
    History,
    Own,
    Of { id: u16, tier: u8 },
}

/// What was dealt in one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MarketDay {
    pub deals: u32,
    pub total: u64,
    pub highest: u64,
    pub lowest: u64,
}

/// What the market tells of a kind of thing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketDetails {
    pub id: u16,
    pub tier: u8,
    /// Empty for what says nothing of it: armor, attack, places, defence, description, how long it lasts, protection,
    /// level, magic level, vocations, spell, skills, charges, kind of weapon, weight, augments, places for imbuements,
    /// magic shield, cleave, reflection, perfect shot, class, bond, mantra, imbuement and tier.
    pub texts: Vec<String>,
    pub bought: Vec<MarketDay>,
    pub sold: Vec<MarketDay>,
}

impl Input<'_> {
    fn day(&mut self) -> Result<MarketDay> {
        let (deals, total) = (self.u32()?, self.u64()?);
        Ok(MarketDay { deals, total, highest: self.u64()?, lowest: self.u64()? })
    }

    fn days(&mut self) -> Result<Vec<MarketDay>> {
        (0..self.u8()?).map(|_| self.day()).collect()
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn market(&mut self) -> Result<Message> {
        let own = self.input.u8()?;
        let Message::Stored(goods) = self.stored()? else { return Err(MessageProblem::Unknown) };
        Ok(Message::Market { own, goods })
    }

    pub(super) fn market_details(&mut self) -> Result<Message> {
        let (id, tier) = self.kind()?;
        let texts = (0..MARKET_TEXTS).map(|_| Ok(self.input.text()?)).collect::<Result<_>>()?;
        let (bought, sold) = (self.input.days()?, self.input.days()?);
        Ok(Message::MarketDetails(Box::new(MarketDetails { id, tier, texts, bought, sold })))
    }

    pub(super) fn offers(&mut self) -> Result<Message> {
        let page = match self.input.u8()? {
            1 => OfferPage::History,
            2 => OfferPage::Own,
            3 => {
                let (id, tier) = self.kind()?;
                OfferPage::Of { id, tier }
            }
            _ => return Err(MessageProblem::Unknown),
        };
        let (buys, sells) = (self.offers_of(page)?, self.offers_of(page)?);
        Ok(Message::Offers { page, buys, sells })
    }

    fn offers_of(&mut self, page: OfferPage) -> Result<Vec<Offer>> {
        // Each one is read from what came, so a wrong number ends the message before it takes memory.
        let mut offers = Vec::new();
        for _ in 0..self.input.u32()? {
            let id = OfferId { time: self.input.u32()?, number: self.input.u16()? };
            let (item, tier) = if let OfferPage::Of { id, tier } = page { (id, tier) } else { self.kind()? };
            let (amount, price) = (self.input.u16()?, self.input.u64()?);
            let by = if matches!(page, OfferPage::Of { .. }) { self.input.text()? } else { String::new() };
            let end = match page {
                OfferPage::History => match self.input.u8()? {
                    0 => OfferEnd::Active,
                    1 => OfferEnd::Cancelled,
                    2 => OfferEnd::Expired,
                    3 => OfferEnd::Accepted,
                    _ => return Err(MessageProblem::Unknown),
                },
                _ => OfferEnd::Active,
            };
            offers.push(Offer { id, item, tier, amount, price, by, end });
        }
        Ok(offers)
    }
}
