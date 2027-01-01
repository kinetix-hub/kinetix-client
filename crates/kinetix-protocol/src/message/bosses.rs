// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bosses: how well the character knows each one, the ones that it chose to get more from, and how long it has to
//! wait for the others.

mod difficulty;

use super::{MessageProblem, Result};
use crate::bytes::Input;
pub use difficulty::{Difficulty, DifficultyNews, DifficultyQuestion};

/// How hard it is to find a boss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum BossRank {
    #[default]
    Bane,
    Archfoe,
    Nemesis,
}

/// For prowess, expertise and mastery of a boss of one rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BossSteps {
    pub kills: [u16; 3],
    /// The boss points that each one gives.
    pub points: [u16; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BossNews {
    /// By the rank.
    Rules([BossSteps; 3]),
    /// Every boss. Which ones are followed comes apart, with the creatures.
    All(Vec<BossLine>),
    Places(Box<BossPlaces>),
    /// Something new is known of this boss.
    Learned(u16),
    /// Since 1970, in seconds, when each boss that was defeated can be fought again.
    Waits(Vec<(u16, u64)>),
    Difficulty(DifficultyNews),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BossLine {
    pub race: u16,
    pub rank: BossRank,
    pub kills: u32,
}

/// A boss in one of the places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChosenBoss {
    pub race: u16,
    pub rank: BossRank,
    pub kills: u32,
    /// In percent.
    pub loot_bonus: u16,
    /// For how many a kill counts. Only the boss of the day has it.
    pub kill_bonus: u8,
    /// Gold to take it out.
    pub price: u32,
    /// It is the boss of the day, which gives nothing here.
    pub is_inactive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossPlace {
    /// Until there are so many boss points. 0 when something else opens it.
    Closed(u32),
    Open(Option<ChosenBoss>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BossPlaces {
    pub points: u32,
    /// For the next bonus.
    pub needed: u32,
    /// In percent, now and then.
    pub bonuses: [u16; 2],
    /// The two of the character, and the boss of the day.
    pub places: [BossPlace; 3],
    /// The ones that can be chosen.
    pub known: Vec<(u16, BossRank)>,
}

impl Input<'_> {
    pub(super) fn bosses(&mut self, code: u8) -> Result<BossNews> {
        Ok(match code {
            0x2F => BossNews::Difficulty(self.difficulty_news()?),
            0x61 => {
                let mut rules = [BossSteps::default(); 3];
                for rule in &mut rules {
                    rule.kills = [self.u16()?, self.u16()?, self.u16()?];
                }
                for rule in &mut rules {
                    rule.points = [self.u16()?, self.u16()?, self.u16()?];
                }
                BossNews::Rules(rules)
            }
            0x62 => BossNews::Places(Box::new(self.boss_places()?)),
            0x73 => BossNews::All((0..self.u16()?).map(|_| self.boss_line()).collect::<Result<_>>()?),
            0xBD => BossNews::Waits((0..self.u16()?).map(|_| Ok((self.boss()?, self.u64()?))).collect::<Result<_>>()?),
            _ => BossNews::Learned(self.boss()?),
        })
    }

    /// The number is wider than the ones of the creatures, which are the same.
    fn boss(&mut self) -> Result<u16> {
        let race = self.u32()?;
        u16::try_from(race).map_err(|_| MessageProblem::Value { what: "the number of a boss", value: race as u16 })
    }

    fn boss_rank(&mut self) -> Result<BossRank> {
        match self.u8()? {
            0 => Ok(BossRank::Bane),
            1 => Ok(BossRank::Archfoe),
            2 => Ok(BossRank::Nemesis),
            other => Err(MessageProblem::Value { what: "the rank of a boss", value: other.into() }),
        }
    }

    fn boss_line(&mut self) -> Result<BossLine> {
        let line = BossLine { race: self.boss()?, rank: self.boss_rank()?, kills: self.u32()? };
        // The official client reads the first one and does nothing with it. The other tells that it is followed.
        self.u16()?;
        Ok(line)
    }

    fn boss_places(&mut self) -> Result<BossPlaces> {
        let (points, needed, bonuses) = (self.u32()?, self.u32()?, [self.u16()?, self.u16()?]);
        let places = [self.boss_place()?, self.boss_place()?, self.boss_place()?];
        let count = if self.flag()? { self.u16()? } else { 0 };
        let known = (0..count).map(|_| Ok((self.boss()?, self.boss_rank()?))).collect::<Result<_>>()?;
        Ok(BossPlaces { points, needed, bonuses, places, known })
    }

    fn boss_place(&mut self) -> Result<BossPlace> {
        if !self.flag()? {
            return Ok(BossPlace::Closed(self.u32()?));
        }
        let race = self.boss()?;
        if race == 0 {
            return Ok(BossPlace::Open(None));
        }
        let (rank, kills, loot_bonus, kill_bonus) = (self.boss_rank()?, self.u32()?, self.u16()?, self.u8()?);
        // The rank again.
        self.u8()?;
        let (price, is_inactive) = (self.u32()?, self.flag()?);
        Ok(BossPlace::Open(Some(ChosenBoss { race, rank, kills, loot_bonus, kill_bonus, price, is_inactive })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Output;

    fn read(code: u8, out: Output) -> Result<BossNews> {
        let bytes = out.done();
        let mut input = Input::new(&bytes);
        let news = input.bosses(code)?;
        assert!(input.left().is_empty(), "{:?}", input.left());
        Ok(news)
    }

    #[test]
    fn the_bosses_come_with_their_steps() {
        let rules = (1..=18).fold(Output::default(), |out, number| out.u16(number));
        let Ok(BossNews::Rules(rules)) = read(0x61, rules) else { panic!() };
        assert_eq!(rules[1], BossSteps { kills: [4, 5, 6], points: [13, 14, 15] });

        let all = Output::default().u16(1).u32(300).u8(2).u32(7).u8(0).u8(1);
        let line = BossLine { race: 300, rank: BossRank::Nemesis, kills: 7 };
        assert_eq!(read(0x73, all), Ok(BossNews::All(vec![line])));
        assert_eq!(read(0xE6, Output::default().u32(300)), Ok(BossNews::Learned(300)));
        let waits = Output::default().u16(1).u32(300).u32(9).u32(0);
        assert_eq!(read(0xBD, waits), Ok(BossNews::Waits(vec![(300, 9)])));
    }

    #[test]
    fn a_place_is_closed_empty_or_has_a_boss() {
        let out = Output::default().u32(480).u32(510).u16(61).u16(62);
        let out = out.u8(1).u32(9).u8(1).u32(6).u16(50).u8(3).u8(1).u32(700).u8(1);
        let out = out.u8(0).u32(1500).u8(1).u32(0).u8(1).u16(1).u32(8).u8(0);
        let Ok(BossNews::Places(places)) = read(0x62, out) else { panic!() };
        assert_eq!((places.points, places.needed, places.bonuses), (480, 510, [61, 62]));
        let (rank, is_inactive) = (BossRank::Archfoe, true);
        let boss = ChosenBoss { race: 9, rank, kills: 6, loot_bonus: 50, kill_bonus: 3, price: 700, is_inactive };
        assert_eq!(places.places, [BossPlace::Open(Some(boss)), BossPlace::Closed(1500), BossPlace::Open(None)]);
        assert_eq!(places.known, [(8, BossRank::Bane)]);

        let closed = |out: Output| out.u8(0).u32(0);
        let nothing = closed(closed(closed(Output::default().u32(0).u32(0).u16(25).u16(26)))).u8(0);
        assert!(matches!(read(0x62, nothing), Ok(BossNews::Places(places)) if places.known.is_empty()));
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        assert!(read(0x73, Output::default().u16(1).u32(300).u8(3).u32(7).u16(0)).is_err());
        assert!(read(0xE6, Output::default().u32(70_000)).is_err());
        assert!(read(0xBD, Output::default().u16(9).u32(1)).is_err());
    }
}
