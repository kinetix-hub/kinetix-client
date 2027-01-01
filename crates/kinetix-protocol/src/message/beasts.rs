// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bestiary: its classes, the creatures of each one, and what is known of a creature. The more of them the
//! character kills, the more the server tells.

use super::bosses::BossNews;
use super::charms::CharmBook;
use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// The stage in which everything is known.
const LAST_STAGE: u8 = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum BeastNews {
    /// Every class of the bestiary.
    Classes(Vec<BeastClass>),
    /// The creatures of a class. Without its name, they are the ones of a search.
    List {
        class: String,
        beasts: Vec<BeastLine>,
        /// How many creatures have their Animus Mastery.
        masteries: u16,
    },
    Page(Box<BeastPage>),
    /// Something new is known of this creature.
    Learned(u16),
    Charms(CharmBook),
    Bosses(BossNews),
    /// The creatures, or the bosses, that stay in sight at the side.
    Followed {
        bosses: bool,
        all: Vec<FollowedBeast>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeastClass {
    pub name: String,
    pub creatures: u16,
    pub known: u16,
}

/// How hard a creature is, from 0 to 5, and how seldom it is seen, from 0 to 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeastRank {
    pub difficulty: u8,
    pub rarity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeastLine {
    pub race: u16,
    /// Whether an Echo Warden of its kind was defeated.
    pub warden: bool,
    /// From 0, when nothing is known, to 4.
    pub stage: u8,
    /// `None` while nothing is known.
    pub rank: Option<BeastRank>,
    /// What its Animus Mastery gives now, in thousandths. 0 without it.
    pub mastery: u16,
}

/// What a creature leaves. Without its number, the character does not know yet what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeastLoot {
    pub item: u16,
    pub name: String,
    /// Whether more than one may come at once.
    pub many: bool,
    /// From 0, common, to 4, very rare.
    pub rarity: u8,
    /// Only while some event goes on.
    pub event: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeastReach {
    Near,
    Afar,
    Never,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeastStrength {
    /// What the character gets when everything is known.
    pub charm_points: u16,
    pub attacks: BeastReach,
    pub casts: bool,
    pub health: u32,
    pub experience: u32,
    pub speed: u16,
    pub armor: u16,
    pub mitigation: f64,
}

/// How many were killed, and how many it takes for each stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeastKills {
    pub done: u32,
    pub steps: [u16; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeastPage {
    pub class: String,
    pub line: BeastLine,
    pub masteries: u16,
    pub kills: BeastKills,
    pub loot: Vec<BeastLoot>,
    /// From the second stage on.
    pub strength: Option<BeastStrength>,
    /// From the third stage on: each element, by its number, and how much of it gets through, in percent.
    pub elements: Vec<(u8, i16)>,
    pub places: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowedBeast {
    pub race: u16,
    pub kills: BeastKills,
    pub is_done: bool,
}

impl Input<'_> {
    pub(super) fn beasts(&mut self, code: u8) -> Result<Message> {
        let news = match code {
            0xD5 => {
                let count = self.u16()?;
                let class = |_| Ok(BeastClass { name: self.text()?, creatures: self.u16()?, known: self.u16()? });
                BeastNews::Classes((0..count).map(class).collect::<Result<_>>()?)
            }
            0xD6 => {
                let class = self.text()?;
                let beasts = (0..self.u16()?).map(|_| self.beast_line()).collect::<Result<_>>()?;
                BeastNews::List { class, beasts, masteries: self.u16()? }
            }
            0xD7 => BeastNews::Page(Box::new(self.beast_page()?)),
            0xD8 => BeastNews::Charms(self.charm_book()?),
            0xD9 => BeastNews::Learned(self.u16()?),
            0x2F | 0x61 | 0x62 | 0x73 | 0xBD | 0xE6 => BeastNews::Bosses(self.bosses(code)?),
            _ => {
                let (bosses, count) = (self.flag()?, self.u8()?);
                let one =
                    |_| Ok(FollowedBeast { race: self.u16()?, kills: self.beast_kills()?, is_done: self.flag()? });
                BeastNews::Followed { bosses, all: (0..count).map(one).collect::<Result<_>>()? }
            }
        };
        Ok(Message::Beasts(Box::new(news)))
    }

    fn beast_line(&mut self) -> Result<BeastLine> {
        let (race, warden, stage) = (self.u16()?, self.flag()?, self.beast_stage()?);
        let rank = if stage > 0 { Some(self.beast_rank()?) } else { None };
        Ok(BeastLine { race, warden, stage, rank, mastery: self.u16()? })
    }

    fn beast_stage(&mut self) -> Result<u8> {
        match self.u8()? {
            stage @ 0..=LAST_STAGE => Ok(stage),
            other => Err(MessageProblem::Value { what: "how much is known of a creature", value: other.into() }),
        }
    }

    fn beast_rank(&mut self) -> Result<BeastRank> {
        Ok(BeastRank { difficulty: self.u8()?, rarity: self.u8()? })
    }

    fn beast_kills(&mut self) -> Result<BeastKills> {
        Ok(BeastKills { done: self.u32()?, steps: [self.u16()?, self.u16()?, self.u16()?] })
    }

    fn beast_page(&mut self) -> Result<BeastPage> {
        let (race, class, stage) = (self.u16()?, self.text()?, self.beast_stage()?);
        let (mastery, masteries) = (self.u16()?, self.u16()?);
        let (kills, warden) = (self.beast_kills()?, self.flag()?);
        let line = BeastLine { race, warden, stage, rank: None, mastery };
        let (loot, strength, elements, places) = (Vec::new(), None, Vec::new(), Vec::new());
        let mut page = BeastPage { class, line, masteries, kills, loot, strength, elements, places };
        if stage > 0 {
            page.line.rank = Some(self.beast_rank()?);
            page.loot = (0..self.u8()?).map(|_| self.beast_loot()).collect::<Result<_>>()?;
        }
        if stage > 1 {
            page.strength = Some(self.beast_strength()?);
        }
        if stage > 2 {
            let count = self.u8()?;
            // It is below zero for what heals it.
            let element = |_| Ok((self.u8()?, self.u16()?.cast_signed()));
            page.elements = (0..count).map(element).collect::<Result<_>>()?;
            page.places = (0..self.u16()?).map(|_| Ok(self.text()?)).collect::<Result<_>>()?;
        }
        Ok(page)
    }

    fn beast_loot(&mut self) -> Result<BeastLoot> {
        let (item, rarity, event) = (self.u16()?, self.u8()?, self.flag()?);
        let (name, many) = if item > 0 { (self.text()?, self.flag()?) } else { (String::new(), false) };
        Ok(BeastLoot { item, name, many, rarity, event })
    }

    fn beast_strength(&mut self) -> Result<BeastStrength> {
        let charm_points = self.u16()?;
        let attacks = match self.u8()? {
            0 => BeastReach::Near,
            1 => BeastReach::Afar,
            2 => BeastReach::Never,
            other => return Err(MessageProblem::Value { what: "how a creature attacks", value: other.into() }),
        };
        Ok(BeastStrength {
            charm_points,
            attacks,
            casts: self.flag()?,
            health: self.u32()?,
            experience: self.u32()?,
            speed: self.u16()?,
            armor: self.u16()?,
            mitigation: self.decimal()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Output;

    fn read(code: u8, out: Output) -> BeastNews {
        let bytes = out.done();
        let mut input = Input::new(&bytes);
        let Ok(Message::Beasts(news)) = input.beasts(code) else { panic!("not read") };
        assert!(input.left().is_empty(), "{:?}", input.left());
        *news
    }

    #[test]
    fn classes_and_their_creatures_are_told() {
        let classes = Output::default().u16(2).text("Bird").u16(15).u16(3).text("Demon").u16(40).u16(0);
        let BeastNews::Classes(classes) = read(0xD5, classes) else { panic!() };
        assert_eq!(classes[0], BeastClass { name: "Bird".into(), creatures: 15, known: 3 });
        assert_eq!(classes.len(), 2);

        let list = Output::default().text("Bird").u16(2).u16(217).u8(0).u8(0).u16(0);
        let list = list.u16(8).u8(1).u8(4).u8(2).u8(3).u16(20).u16(7);
        let BeastNews::List { class, beasts, masteries } = read(0xD6, list) else { panic!() };
        assert_eq!((class.as_str(), masteries), ("Bird", 7));
        assert_eq!(beasts[0], BeastLine { race: 217, warden: false, stage: 0, rank: None, mastery: 0 });
        let rank = Some(BeastRank { difficulty: 2, rarity: 3 });
        assert_eq!(beasts[1], BeastLine { race: 8, warden: true, stage: 4, rank, mastery: 20 });
    }

    #[test]
    fn a_creature_is_told_as_it_is_known() {
        let page = |stage| {
            let first = Output::default().u16(21).text("Mammal").u8(stage).u16(20).u16(7).u32(600);
            let first = first.u16(25).u16(250).u16(500).u8(1);
            if stage == 0 {
                return first;
            }
            let loot = first.u8(1).u8(0).u8(2).u16(0).u8(4).u8(1).u16(3031).u8(0).u8(0).text("gold coin").u8(1);
            if stage == 1 {
                return loot;
            }
            let strength = loot.u16(5).u8(1).u8(1).u32(20).u32(5).u16(67).u16(1).u8(2).u32(0x8000_0000 - 1 + 13);
            if stage == 2 {
                return strength;
            }
            strength.u8(2).u8(0).u16(100).u8(7).u16(0xFFF6).u16(1).text("Thais")
        };
        let read = |stage| {
            let BeastNews::Page(page) = read(0xD7, page(stage)) else { panic!() };
            *page
        };
        let first = read(0);
        assert_eq!(first.kills, BeastKills { done: 600, steps: [25, 250, 500] });
        assert!(first.line.warden && first.line.rank.is_none() && first.loot.is_empty());

        let loot = read(1).loot;
        assert_eq!((loot[0].item, loot[0].rarity, loot[0].event), (0, 4, true));
        assert_eq!((loot[1].item, loot[1].name.as_str(), loot[1].many), (3031, "gold coin", true));

        let strength = read(2).strength.unwrap();
        assert_eq!((strength.charm_points, strength.attacks, strength.casts), (5, BeastReach::Afar, true));
        assert_eq!((strength.health, strength.speed, strength.armor), (20, 67, 1));
        assert!((strength.mitigation - 0.13).abs() < 0.001, "{}", strength.mitigation);

        let last = read(4);
        assert_eq!((last.elements, last.places), (vec![(0, 100), (7, -10)], vec!["Thais".to_owned()]));
    }

    #[test]
    fn followed_creatures_and_bosses_come_apart() {
        let one = |bosses: u8| Output::default().u8(bosses).u8(1).u16(21).u32(30).u16(25).u16(250).u16(500).u8(0);
        let all =
            vec![FollowedBeast { race: 21, kills: BeastKills { done: 30, steps: [25, 250, 500] }, is_done: false }];
        assert_eq!(read(0xB9, one(0)), BeastNews::Followed { bosses: false, all: all.clone() });
        assert_eq!(read(0xB9, one(1)), BeastNews::Followed { bosses: true, all });
        assert_eq!(read(0xD9, Output::default().u16(21)), BeastNews::Learned(21));
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        let line = Output::default().text("Bird").u16(1).u16(217).u8(0).u8(5).u16(0).u16(0).done();
        assert!(Input::new(&line).beasts(0xD6).is_err());
        let cut = Output::default().u16(9).text("Bird").done();
        assert!(Input::new(&cut).beasts(0xD5).is_err());
    }
}
