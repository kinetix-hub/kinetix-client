// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a hunt gives, costs and hits, alone or in a party. The client adds it up.

use kinetix_core::ItemParts;

use super::{Item, ItemTypes, Message, MessageProblem, Messages, Outfit, Result};
use crate::bytes::Input;

/// Something that happened in a hunt.
#[derive(Debug, Clone, PartialEq)]
pub enum Hunted {
    Healed(u32),
    /// The physical part of a hit and the rest of it, with the element of the rest.
    Dealt {
        physical: u32,
        other: u32,
        element: u8,
    },
    Taken {
        amount: u32,
        element: u8,
        from: String,
    },
    /// One unit of something was used up.
    Used(u16),
    Looted {
        item: Item,
        name: String,
    },
    Killed {
        name: String,
        look: Outfit,
        left: Vec<Item>,
    },
}

/// What someone gave to the hunt of a party.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hunter {
    /// Zero stands for everyone who is not told alone.
    pub number: u32,
    /// Empty when the message has no names.
    pub name: String,
    pub is_in_party: bool,
    pub loot: u64,
    pub supplies: u64,
    pub damage: u64,
    pub healing: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PartyHunt {
    pub seconds: u32,
    /// The number of who leads the party.
    pub leader: u32,
    /// Whether the prices of the leader count, and not the ones of the market.
    pub is_by_leader: bool,
    pub hunters: Vec<Hunter>,
}

/// What something was sold for, on average.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketPrice {
    pub item: u16,
    /// Of what can have one.
    pub tier: Option<u8>,
    pub price: u64,
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn hit(&mut self) -> Result<Message> {
        let input = &mut self.input;
        Ok(Message::Hunted(match input.u8()? {
            0 => Hunted::Healed(input.u32()?),
            1 => Hunted::Dealt { physical: input.u32()?, other: input.u32()?, element: input.u8()? },
            2 => Hunted::Taken { amount: input.u32()?, element: input.u8()?, from: input.text()? },
            value => return Err(MessageProblem::Value { what: "the kind of a hit", value: value.into() }),
        }))
    }

    pub(super) fn looted(&mut self) -> Result<Message> {
        Ok(Message::Hunted(Hunted::Looted { item: self.item()?, name: self.input.text()? }))
    }

    pub(super) fn killed(&mut self) -> Result<Message> {
        let (name, look) = (self.input.text()?, self.input.figure()?);
        let count = self.input.u8()?;
        let left = (0..count).map(|_| self.item()).collect::<Result<_>>()?;
        Ok(Message::Hunted(Hunted::Killed { name, look, left }))
    }

    pub(super) fn market_prices(&mut self) -> Result<Message> {
        let count = self.input.u16()?;
        let price = |_| {
            let item = self.input.u16()?;
            let parts = self.types.parts(item).ok_or(MessageProblem::NoItem(item))?;
            let tier = if parts.has(ItemParts::TIER) { Some(self.input.u8()?) } else { None };
            Ok(MarketPrice { item, tier, price: self.input.u64()? })
        };
        Ok(Message::MarketPrices((0..count).map(price).collect::<Result<_>>()?))
    }
}

impl Input<'_> {
    /// Losses are below zero.
    pub(super) fn experience(&mut self) -> Result<Message> {
        Ok(Message::Experience { raw: self.u64()?.cast_signed(), total: self.u64()?.cast_signed() })
    }

    pub(super) fn party_hunt(&mut self) -> Result<Message> {
        let (seconds, leader, is_by_leader) = (self.u32()?, self.u32()?, self.flag()?);
        let count = self.u8()?;
        let hunter = |_| {
            Ok(Hunter {
                number: self.u32()?,
                name: String::new(),
                is_in_party: self.flag()?,
                loot: self.u64()?,
                supplies: self.u64()?,
                damage: self.u64()?,
                healing: self.u64()?,
            })
        };
        let mut hunters = (0..count).map(hunter).collect::<Result<Vec<_>>>()?;
        if self.flag()? {
            for _ in 0..self.u8()? {
                let (number, name) = (self.u32()?, self.text()?);
                if let Some(hunter) = hunters.iter_mut().find(|hunter| hunter.number == number) {
                    hunter.name = name;
                }
            }
        }
        Ok(Message::PartyHunt(Box::new(PartyHunt { seconds, leader, is_by_leader, hunters })))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Reader;
    use super::*;
    use crate::bytes::Output;

    /// Item 100 has an amount and 102 has a tier.
    fn read(message: Output) -> Message {
        let types = |item: u16| match item {
            100 => Some(ItemParts::AMOUNT),
            102 => Some(ItemParts::TIER),
            _ => None,
        };
        let message = message.done();
        for size in 1..message.len() {
            assert!(Reader::default().read(&message[..size], &types).next().unwrap().is_err(), "{size}");
        }
        let read: Vec<_> = Reader::default().read(&message, &types).collect();
        assert_eq!(read.len(), 1, "{read:?}");
        read.into_iter().next().unwrap().unwrap()
    }

    fn start(code: u8) -> Output {
        Output::default().u8(code)
    }

    #[test]
    fn hits_kills_and_things_are_read() {
        assert_eq!(read(start(0xCC).u8(0).u32(70)), Message::Hunted(Hunted::Healed(70)));
        let dealt = Hunted::Dealt { physical: 5, other: 9, element: 3 };
        assert_eq!(read(start(0xCC).u8(1).u32(5).u32(9).u8(3)), Message::Hunted(dealt));
        let taken = Hunted::Taken { amount: 8, element: 1, from: "Rat".into() };
        assert_eq!(read(start(0xCC).u8(2).u32(8).u8(1).text("Rat")), Message::Hunted(taken));
        assert_eq!(read(start(0xCE).u16(100)), Message::Hunted(Hunted::Used(100)));
        let looted = read(start(0xCF).u16(100).u8(7).text("a coin"));
        assert!(matches!(looted, Message::Hunted(Hunted::Looted { item, name }) if item.id == 100 && name == "a coin"));
        let killed = read(start(0xD1).text("Rat").u16(21).bytes(&[0; 5]).u8(1).u16(100).u8(3));
        let Message::Hunted(Hunted::Killed { name, look, left }) = killed else { panic!() };
        assert!(name == "Rat" && look.look == 21 && left.len() == 1);
    }

    #[test]
    fn experience_can_be_lost() {
        let lost = start(0xAF).bytes(&(-30_i64).to_le_bytes()).bytes(&45_i64.to_le_bytes());
        assert_eq!(read(lost), Message::Experience { raw: -30, total: 45 });
    }

    #[test]
    fn prices_have_a_tier_only_when_the_thing_has() {
        let prices = start(0xCD).u16(2).u16(100).u32(1).u32(0).u16(102).u8(1).u32(9).u32(0);
        let expected =
            [MarketPrice { item: 100, tier: None, price: 1 }, MarketPrice { item: 102, tier: Some(1), price: 9 }];
        assert_eq!(read(prices), Message::MarketPrices(expected.into()));
    }

    #[test]
    fn the_hunt_of_a_party_has_its_names_apart() {
        let long = |out: Output, numbers: [u32; 4]| numbers.iter().fold(out, |out, number| out.u32(*number).u32(0));
        let first = long(start(0x2B).u32(60).u32(7).u8(1).u8(2).u32(7).u8(1), [1, 2, 3, 4]);
        let both = long(first.u32(8).u8(0), [5, 6, 7, 8]);
        let hunter = |number, name: &str, is_in_party, [loot, supplies, damage, healing]: [u64; 4]| Hunter {
            number,
            name: name.into(),
            is_in_party,
            loot,
            supplies,
            damage,
            healing,
        };
        let expected = PartyHunt {
            seconds: 60,
            leader: 7,
            is_by_leader: true,
            hunters: vec![hunter(7, "Seven", true, [1, 2, 3, 4]), hunter(8, "", false, [5, 6, 7, 8])],
        };
        // A name of nobody is not kept.
        let named = both.u8(1).u8(2).u32(9).text("Nine").u32(7).text("Seven");
        assert_eq!(read(named), Message::PartyHunt(Box::new(expected)));
    }
}
