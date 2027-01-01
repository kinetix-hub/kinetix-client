// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The task board: creatures to hunt for a prize, the tasks of the week and what the points of both buy.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BountyStage {
    Offered,
    Hunted,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounty {
    /// Its place in the list, by which it is chosen.
    pub index: u8,
    pub race: u16,
    pub required: u16,
    pub current: u16,
    pub experience: u32,
    /// The experience when it is an elite one.
    pub elite_experience: u32,
    pub points: u16,
    pub elite_points: u16,
    pub dust: u16,
    pub stage: BountyStage,
    /// 0 is a common one, 1 silver, 2 gold and 3 platinum.
    pub tier: u8,
    pub is_elite: bool,
    /// Its chance of being a better one went up.
    pub is_escalated: bool,
    pub is_beast_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RerollClaim {
    Ready,
    Claimed,
    /// No more tokens can be kept.
    Full,
}

/// One of the gifts of the talisman.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TalismanGift {
    pub level: u16,
    /// There are more levels, and points for the next one.
    pub may_rise: bool,
    pub price: u16,
}

/// Where the player tells which creatures should come more often and which should not come. 0 is nobody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BountyPlace {
    pub is_open: bool,
    pub wanted: u16,
    pub unwanted: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bounties {
    pub tasks: Vec<Bounty>,
    pub rerolls: u8,
    pub claim: RerollClaim,
    pub difficulty: u8,
    /// Whether the next ones are elite ones.
    pub is_elite: bool,
    /// Damage, life leech, loot and bestiary.
    pub talisman: [TalismanGift; 4],
    pub places: Vec<BountyPlace>,
    pub most_rerolls: u8,
}

/// `race` is 0 for any creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeeklyKill {
    pub race: u16,
    pub required: u16,
    pub current: u16,
    pub is_beast_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeeklyDelivery {
    pub index: u8,
    pub item: u32,
    pub required: u32,
    /// What the character has of it.
    pub owned: u32,
    pub is_done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyTasks {
    pub any: WeeklyKill,
    pub kills: Vec<WeeklyKill>,
    pub deliveries: Vec<WeeklyDelivery>,
    pub difficulty: u8,
    /// The hardest one that the character may choose.
    pub hardest: u8,
    /// The week ended, and how hard the next one will be is to be chosen.
    pub is_choosing: bool,
    pub kill_experience: u32,
    pub delivery_experience: u32,
    pub kills_done: u8,
    pub deliveries_done: u8,
    /// When it ends, in seconds since 1970.
    pub ends_at: u32,
    /// Bought in the store, for more tasks each week.
    pub has_expansion: bool,
    pub points: u32,
    pub soulseals: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskWare {
    Item(u32),
    Mount(u32),
    Outfit { look: u32, addons: u8 },
    Furniture { first: u32, second: u32 },
    PromotionPoint { bought: u16 },
    ElitePromotionPoint { bought: u16 },
    WeeklyTalisman,
    MoreRerolls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskOfferState {
    Ready,
    Unavailable,
    TooExpensive,
    NeedsOutfit,
    Owned,
}

/// `name` and `words` are empty for what the client has its own words for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskOffer {
    pub ware: TaskWare,
    pub name: String,
    pub words: String,
    pub price: u32,
    pub state: TaskOfferState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskNews {
    Bounties(Bounties),
    Week(WeeklyTasks),
    Shop(Vec<TaskOffer>),
}

fn wrong<T>(what: &'static str, value: u8) -> Result<T> {
    Err(MessageProblem::Value { what, value: value.into() })
}

impl Input<'_> {
    pub(super) fn soulseals(&mut self) -> Result<Message> {
        let count = self.u16()?;
        Ok(Message::Soulseals((0..count).map(|_| Ok(self.u16()?)).collect::<Result<_>>()?))
    }

    pub(super) fn tasks(&mut self) -> Result<Message> {
        let news = match self.u8()? {
            0 => TaskNews::Bounties(self.bounties()?),
            1 => TaskNews::Week(self.week()?),
            2 => TaskNews::Shop((0..self.u8()?).map(|_| self.task_offer()).collect::<Result<_>>()?),
            value => return wrong("the page of the task board", value),
        };
        Ok(Message::Tasks(Box::new(news)))
    }

    fn bounties(&mut self) -> Result<Bounties> {
        let tasks = (0..self.u8()?).map(|_| self.bounty()).collect::<Result<_>>()?;
        let rerolls = self.u8()?;
        let claim = match self.u8()? {
            0 => RerollClaim::Ready,
            1 => RerollClaim::Claimed,
            2 => RerollClaim::Full,
            value => return wrong("whether a reroll can be claimed", value),
        };
        let (difficulty, is_elite) = (self.u8()?, self.flag()?);
        let mut talisman = [TalismanGift::default(); 4];
        for gift in &mut talisman {
            *gift = TalismanGift { level: self.u16()?, may_rise: self.flag()?, price: self.u16()? };
        }
        let place = |input: &mut Self| -> Result<_> {
            Ok(BountyPlace { is_open: input.flag()?, wanted: input.u16()?, unwanted: input.u16()? })
        };
        let places = (0..self.u8()?).map(|_| place(self)).collect::<Result<_>>()?;
        Ok(Bounties { tasks, rerolls, claim, difficulty, is_elite, talisman, places, most_rerolls: self.u8()? })
    }

    fn bounty(&mut self) -> Result<Bounty> {
        let (index, race, required) = (self.u8()?, self.u16()?, self.u16()?);
        let (experience, elite_experience) = (self.u32()?, self.u32()?);
        let (points, current) = (self.u16()?, self.u16()?);
        let stage = match self.u8()? {
            0 => BountyStage::Offered,
            1 => BountyStage::Hunted,
            2 => BountyStage::Done,
            value => return wrong("the stage of a bounty", value),
        };
        Ok(Bounty {
            index,
            race,
            required,
            current,
            experience,
            elite_experience,
            points,
            stage,
            tier: self.u8()?,
            is_elite: self.flag()?,
            dust: self.u16()?,
            is_escalated: self.flag()?,
            is_beast_complete: self.flag()?,
            elite_points: self.u16()?,
        })
    }

    fn week(&mut self) -> Result<WeeklyTasks> {
        let any = WeeklyKill { required: self.u16()?, current: self.u16()?, ..WeeklyKill::default() };
        let kill = |input: &mut Self| -> Result<_> {
            let (race, required, current) = (input.u16()?, input.u16()?, input.u16()?);
            Ok(WeeklyKill { race, required, current, is_beast_complete: input.flag()? })
        };
        let kills = (0..self.u8()?).map(|_| kill(self)).collect::<Result<_>>()?;
        let delivery = |input: &mut Self| -> Result<_> {
            let (index, item, required, owned) = (input.u8()?, input.u32()?, input.u32()?, input.u32()?);
            Ok(WeeklyDelivery { index, item, required, owned, is_done: input.flag()? })
        };
        let deliveries = (0..self.u8()?).map(|_| delivery(self)).collect::<Result<_>>()?;
        let difficulty = self.u8()?;
        let (kill_experience, delivery_experience) = (self.u32()?, self.u32()?);
        let (kills_done, deliveries_done) = (self.u8()?, self.u8()?);
        Ok(WeeklyTasks {
            any,
            kills,
            deliveries,
            difficulty,
            kill_experience,
            delivery_experience,
            kills_done,
            deliveries_done,
            is_choosing: self.flag()?,
            hardest: self.u8()?,
            ends_at: self.u32()?,
            has_expansion: self.flag()?,
            points: self.u32()?,
            soulseals: self.u32()?,
        })
    }

    fn task_offer(&mut self) -> Result<TaskOffer> {
        let kind = self.u8()?;
        let (name, words) = if kind < 4 { (self.text()?, self.text()?) } else { Default::default() };
        let ware = match kind {
            0 => TaskWare::Item(self.u32()?),
            1 => TaskWare::Mount(self.u32()?),
            2 => TaskWare::Outfit { look: self.u32()?, addons: self.u8()? },
            3 => TaskWare::Furniture { first: self.u32()?, second: self.u32()? },
            4 => TaskWare::PromotionPoint { bought: self.u16()? },
            5 => TaskWare::ElitePromotionPoint { bought: self.u16()? },
            6 => TaskWare::WeeklyTalisman,
            7 => TaskWare::MoreRerolls,
            value => return wrong("what the task board sells", value),
        };
        let price = self.u32()?;
        let state = match self.u8()? {
            0 => TaskOfferState::Ready,
            1 => TaskOfferState::Unavailable,
            2 => TaskOfferState::TooExpensive,
            3 => TaskOfferState::NeedsOutfit,
            4 => TaskOfferState::Owned,
            value => return wrong("whether something can be bought with tasks", value),
        };
        Ok(TaskOffer { ware, name, words, price, state })
    }
}
