// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Talks with who is not a player, and what they buy and sell.

use super::{Message, Result};
use crate::bytes::Input;

/// Who the character talks to, and the words that have a button.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NpcTalk {
    pub partners: Vec<u32>,
    /// Each one with the number of its picture.
    pub words: Vec<(u8, String)>,
}

/// Something that an NPC trades.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ware {
    pub item: u16,
    /// The number of what it is full of.
    pub fluid: u8,
    pub name: String,
    /// In hundredths of an ounce.
    pub weight: u32,
    /// What the character pays for one, or zero when it is not sold.
    pub asks: u32,
    /// What the character receives for one, or zero when it is not bought.
    pub pays: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shop {
    pub npc: String,
    /// The item that is paid with.
    pub currency: u16,
    /// Empty when it is gold.
    pub currency_name: String,
    pub wares: Vec<Ware>,
}

impl Input<'_> {
    pub(super) fn npc_talk(&mut self) -> Result<Message> {
        if self.flag()? {
            return Ok(Message::NpcTalk(NpcTalk::default()));
        }
        let partners = (0..self.u8()?).map(|_| Ok(self.u32()?)).collect::<Result<_>>()?;
        let words = (0..self.u8()?).map(|_| Ok((self.u8()?, self.text()?))).collect::<Result<_>>()?;
        Ok(Message::NpcTalk(NpcTalk { partners, words }))
    }

    pub(super) fn shop(&mut self) -> Result<Message> {
        let (npc, currency, currency_name, count) = (self.text()?, self.u16()?, self.text()?, self.u16()?);
        let ware = |_| {
            Ok(Ware {
                item: self.u16()?,
                fluid: self.u8()?,
                name: self.text()?,
                weight: self.u32()?,
                asks: self.u32()?,
                pays: self.u32()?,
            })
        };
        let wares = (0..count).map(ware).collect::<Result<_>>()?;
        Ok(Message::Shop(Box::new(Shop { npc, currency, currency_name, wares })))
    }

    pub(super) fn goods(&mut self) -> Result<Message> {
        let goods = (0..self.u16()?).map(|_| Ok((self.u16()?, self.u16()?)));
        Ok(Message::Goods(goods.collect::<Result<_>>()?))
    }

    pub(super) fn coins(&mut self) -> Result<Message> {
        self.u8()?;
        let coins = Message::Coins { all: self.u32()?, transferable: self.u32()? };
        // The ones in offers of the market.
        self.u32()?;
        Ok(coins)
    }

    /// How much there is of something. A few kinds are short.
    pub(super) fn resource(&mut self) -> Result<Message> {
        let kind = self.u8()?;
        let amount = match kind {
            0x1E..=0x21 | 0x3C | 0x50 | 0x56 | 0x57 | 0x58..=0x5A => self.u32()?.into(),
            _ => self.u64()?,
        };
        Ok(Message::Resource { kind, amount })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Output;

    #[test]
    fn a_talk_has_who_talks_and_the_words_with_buttons() {
        let talk = Output::default().u8(0).u8(2).u32(7).u32(9).u8(2).u8(0).text("trade").u8(9).text("bye").done();
        let words = vec![(0, "trade".to_owned()), (9, "bye".to_owned())];
        let expected = Message::NpcTalk(NpcTalk { partners: vec![7, 9], words });
        assert_eq!(Input::new(&talk).npc_talk().unwrap(), expected);
        assert_eq!(Input::new(&[1]).npc_talk().unwrap(), Message::NpcTalk(NpcTalk::default()));
        assert!(Input::new(&[0, 3, 1]).npc_talk().is_err(), "it ends before it should");
    }

    #[test]
    fn a_shop_says_what_it_sells_and_what_it_buys() {
        let start = Output::default().text("Rashid").u16(3031).text("").u16(2);
        let shop = start.u16(3003).u8(0).text("rope").u32(1800).u32(50).u32(15);
        let shop = shop.u16(2874).u8(5).text("vial").u32(180).u32(0).u32(5).done();
        let ware = |item, fluid, name: &str, weight, asks, pays| {
            let name = name.to_owned();
            Ware { item, fluid, name, weight, asks, pays }
        };
        let wares = vec![ware(3003, 0, "rope", 1800, 50, 15), ware(2874, 5, "vial", 180, 0, 5)];
        let expected = Shop { npc: "Rashid".into(), currency: 3031, currency_name: String::new(), wares };
        assert_eq!(Input::new(&shop).shop().unwrap(), Message::Shop(Box::new(expected)));
        let goods = Output::default().u16(2).u16(3003).u16(4).u16(2874).u16(60_000).done();
        assert_eq!(Input::new(&goods).goods().unwrap(), Message::Goods(vec![(3003, 4), (2874, 60_000)]));
    }

    #[test]
    fn some_amounts_are_short() {
        let read = |out: Output| Input::new(&out.done()).resource().unwrap();
        let bank = read(Output::default().u8(0).u32(5).u32(1));
        assert_eq!(bank, Message::Resource { kind: 0, amount: (1 << 32) + 5 });
        assert_eq!(read(Output::default().u8(0x1E).u32(5)), Message::Resource { kind: 0x1E, amount: 5 });
    }
}
