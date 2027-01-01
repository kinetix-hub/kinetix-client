// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the Cyclopedia tells of a character, a page at a time.

mod strength;

#[cfg(test)]
mod tests;

pub use strength::{Against, Augment, Defence, ElementParts, Miscellany, OfSkill, Offence, Resistance};

use super::closer::Worn;
use super::{Boost, ItemTypes, Message, MessageProblem, Messages, Outfit, Rates, Result, Skill};
use crate::bytes::Input;

/// How the server numbers the skills of a character here: magic, and then fist, club, sword, axe, distance,
/// shielding and fishing.
const SKILLS: [u8; 8] = [1, 11, 9, 8, 10, 7, 6, 13];

/// Why there is nothing to see in a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unseen {
    NoData,
    NotAllowed,
    MayNotInspect,
}

/// A page, as it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Profile {
    /// The page has nothing to show.
    Unseen {
        page: u8,
        why: Unseen,
    },
    Base(ProfileBase),
    General(Box<General>),
    Deaths(Part<Death>),
    Kills(Part<Victory>),
    Achievements(Achievements),
    /// What it has of each thing.
    Belongings(Vec<Belonging>),
    Looks(Looks),
    Bought(Bought),
    Worn(Worn),
    /// Nothing when the account does not let itself be seen.
    Account(Option<Account>),
    Titles {
        shown: u8,
        all: Vec<Title>,
    },
    Offence(Box<Offence>),
    Defence(Box<Defence>),
    Miscellany(Box<Miscellany>),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileBase {
    pub name: String,
    pub vocation: String,
    pub level: u16,
    pub outfit: Outfit,
    /// Then there are also the pages of the store and of the titles.
    pub is_own: bool,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct General {
    pub experience: u64,
    pub level: u16,
    /// Of the way to the next one, in hundredths of a percent.
    pub progress: u16,
    pub rates: Rates,
    pub health: (u32, u32),
    pub mana: (u32, u32),
    pub soul: u8,
    /// In minutes, as the training. The food is in seconds.
    pub stamina: u16,
    pub food: u16,
    pub training: u16,
    /// With what changes it, and without.
    pub speed: (u16, u16),
    /// All of it, the same without what adds to it, and what is free. In hundredths of an ounce.
    pub capacity: (u32, u32, u32),
    pub magic: Skill,
    /// In the order of `Skills`.
    pub skills: [Skill; 7],
    pub magic_of: Vec<(u8, i16)>,
}

/// One page of a list that has many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part<T> {
    pub page: u16,
    pub pages: u16,
    pub lines: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Death {
    /// Seconds since 1970.
    pub at: u32,
    pub cause: String,
}

/// A player that it killed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Victory {
    pub at: u32,
    pub about: String,
    pub kind: VictoryKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VictoryKind {
    Justified,
    Unjustified,
    GuildWar,
    Assisted,
    Arena,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Achievements {
    pub points: u16,
    /// How many secret ones there are.
    pub secrets: u16,
    pub own: Vec<Achieved>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achieved {
    pub number: u16,
    pub at: u32,
    /// The files of the game do not tell of the secret ones: name, text and grade.
    pub secret: Option<(String, String, u8)>,
}

/// A thing, and how many of it are in each place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Belonging {
    pub item: u16,
    pub tier: u8,
    pub inventory: u32,
    pub store_inbox: u32,
    pub stash: u32,
    pub depot: u32,
    pub inbox: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Looks {
    pub outfits: Vec<Look>,
    pub colors: [u8; 4],
    pub mounts: Vec<Look>,
    pub mount_colors: [u8; 4],
    pub familiars: Vec<Look>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    pub number: u16,
    pub name: String,
    pub addons: u8,
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Origin {
    #[default]
    Standard,
    Quest,
    Store,
}

/// What the character has from the store.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bought {
    /// Seconds left of the boost of the store and of the one of the daily reward.
    pub boosts: (u32, u32),
    pub blessings: Vec<(String, u8)>,
    pub prey_places: u8,
    pub prey_cards: u8,
    pub has_weekly_tasks: bool,
    /// Rewards that can be taken without the shrine.
    pub instant_rewards: u8,
    pub has_charm_expansion: bool,
    pub hirelings: u8,
    pub hireling_jobs: Vec<u8>,
    pub hireling_dresses: Vec<(String, u8)>,
    /// What was bought for the house: the thing, its name and how many.
    pub house_items: Vec<(u16, String, u8)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    pub is_online: bool,
    pub has_premium: bool,
    pub loyalty: String,
    pub badges: Vec<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Title {
    pub number: u8,
    pub name: String,
    pub about: String,
    pub is_permanent: bool,
    pub is_unlocked: bool,
}

impl Input<'_> {
    /// A list with its length in one byte.
    fn few<T>(&mut self, mut one: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        (0..self.u8()?).map(|_| one(self)).collect()
    }

    /// The same in two bytes.
    fn many<T>(&mut self, mut one: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        (0..self.u16()?).map(|_| one(self)).collect()
    }

    fn base(&mut self) -> Result<ProfileBase> {
        let (name, vocation, level) = (self.text()?, self.text()?, self.u16()?);
        let (outfit, is_own) = (self.figure()?, self.flag()?);
        Ok(ProfileBase { name, vocation, level, outfit, is_own, title: self.text()? })
    }

    fn general(&mut self) -> Result<General> {
        let mut page =
            General { experience: self.u64()?, level: self.u16()?, progress: self.u16()?, ..General::default() };
        let rates = &mut page.rates;
        (rates.base, rates.low_level, rates.store.percent) = (self.u16()?, self.u16()?, self.u16()?);
        (rates.stamina, rates.store.seconds, rates.is_sold) = (self.u16()?, self.u16()?, self.flag()?);
        (page.health, page.mana) = ((self.u32()?, self.u32()?), (self.u32()?, self.u32()?));
        (page.soul, page.stamina, page.food, page.training) = (self.u8()?, self.u16()?, self.u16()?, self.u16()?);
        page.speed = (self.u16()?, self.u16()?);
        page.capacity = (self.u32()?, self.u32()?, self.u32()?);
        for _ in 0..self.u8()? {
            let number = self.u8()?;
            let skill = Skill { level: self.u16()?, base: self.u16()?, loyal: self.u16()?, progress: self.u16()? };
            match SKILLS.iter().position(|known| *known == number) {
                Some(0) => page.magic = skill,
                Some(place) => page.skills.iter_mut().skip(place - 1).take(1).for_each(|one| *one = skill),
                None => return Err(MessageProblem::Value { what: "a skill", value: number.into() }),
            }
        }
        page.magic_of = self.few(|input| Ok((input.u8()?, input.u16()?.cast_signed())))?;
        page.rates.daily = Boost { percent: self.u16()?, seconds: self.u16()? };
        page.rates.calendar = self.u16()?;
        Ok(page)
    }

    fn part<T>(&mut self, one: impl FnMut(&mut Self) -> Result<T>) -> Result<Part<T>> {
        Ok(Part { page: self.u16()?, pages: self.u16()?, lines: self.many(one)? })
    }

    fn victory(&mut self) -> Result<Victory> {
        let (at, about) = (self.u32()?, self.text()?);
        let kind = match self.u8()? {
            0 => VictoryKind::Justified,
            1 => VictoryKind::Unjustified,
            2 => VictoryKind::GuildWar,
            3 => VictoryKind::Assisted,
            4 => VictoryKind::Arena,
            value => return Err(MessageProblem::Value { what: "the kind of a kill", value: value.into() }),
        };
        Ok(Victory { at, about, kind })
    }

    fn achievements(&mut self) -> Result<Achievements> {
        let (points, secrets) = (self.u16()?, self.u16()?);
        let own = self.many(|input| {
            let (number, at) = (input.u16()?, input.u32()?);
            let secret = if input.flag()? { Some((input.text()?, input.text()?, input.u8()?)) } else { None };
            Ok(Achieved { number, at, secret })
        })?;
        Ok(Achievements { points, secrets, own })
    }

    fn look(&mut self, has_addons: bool) -> Result<Look> {
        let (number, name) = (self.u16()?, self.text()?);
        let addons = if has_addons { self.u8()? } else { 0 };
        let origin = match self.u8()? {
            0 => Origin::Standard,
            1 => Origin::Quest,
            2 => Origin::Store,
            value => return Err(MessageProblem::Value { what: "where a look is from", value: value.into() }),
        };
        // Whether it is the one that is worn now, which is shown nowhere.
        self.u32()?;
        Ok(Look { number, name, addons, origin })
    }

    fn looks(&mut self) -> Result<Looks> {
        let mut looks = Looks { outfits: self.many(|input| input.look(true))?, ..Looks::default() };
        if !looks.outfits.is_empty() {
            looks.colors = self.colors()?;
        }
        looks.mounts = self.many(|input| input.look(false))?;
        if !looks.mounts.is_empty() {
            looks.mount_colors = self.colors()?;
        }
        looks.familiars = self.many(|input| input.look(false))?;
        Ok(looks)
    }

    fn bought(&mut self) -> Result<Bought> {
        let named = |input: &mut Self| Ok((input.text()?, input.u8()?));
        Ok(Bought {
            boosts: (self.u32()?, self.u32()?),
            blessings: self.few(named)?,
            prey_places: self.u8()?,
            prey_cards: self.u8()?,
            has_weekly_tasks: self.flag()?,
            instant_rewards: self.u8()?,
            has_charm_expansion: self.flag()?,
            hirelings: self.u8()?,
            hireling_jobs: self.few(|input| Ok(input.u8()?))?,
            hireling_dresses: self.few(named)?,
            house_items: self.many(|input| Ok((input.u16()?, input.text()?, input.u8()?)))?,
        })
    }

    fn account(&mut self) -> Result<Option<Account>> {
        if !self.flag()? {
            return Ok(None);
        }
        let (is_online, has_premium, loyalty) = (self.flag()?, self.flag()?, self.text()?);
        let badges = self.few(|input| Ok((input.u32()?, input.text()?)))?;
        Ok(Some(Account { is_online, has_premium, loyalty, badges }))
    }

    fn titles(&mut self) -> Result<Profile> {
        let shown = self.u8()?;
        let all = self.few(|input| {
            let (number, name, about) = (input.u8()?, input.text()?, input.text()?);
            Ok(Title { number, name, about, is_permanent: input.flag()?, is_unlocked: input.flag()? })
        })?;
        Ok(Profile::Titles { shown, all })
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn profile(&mut self) -> Result<Message> {
        let input = &mut self.input;
        let page = input.u8()?;
        let why = match input.u8()? {
            0 => None,
            2 => Some(Unseen::NotAllowed),
            3 => Some(Unseen::MayNotInspect),
            _ => Some(Unseen::NoData),
        };
        if let Some(why) = why {
            return Ok(Message::Profile(Box::new(Profile::Unseen { page, why })));
        }
        let profile = match page {
            0 => Profile::Base(input.base()?),
            1 => Profile::General(Box::new(input.general()?)),
            3 => Profile::Deaths(input.part(|input| Ok(Death { at: input.u32()?, cause: input.text()? }))?),
            4 => Profile::Kills(input.part(Input::victory)?),
            5 => Profile::Achievements(input.achievements()?),
            6 => Profile::Belongings(self.belongings_everywhere()?),
            7 => Profile::Looks(input.looks()?),
            8 => Profile::Bought(input.bought()?),
            9 => Profile::Worn(self.worn()?),
            10 => Profile::Account(input.account()?),
            11 => input.titles()?,
            13 => Profile::Offence(Box::new(input.offence()?)),
            14 => Profile::Defence(Box::new(input.defence()?)),
            15 => Profile::Miscellany(Box::new(input.miscellany()?)),
            value => return Err(MessageProblem::Value { what: "a page of a character", value: value.into() }),
        };
        Ok(Message::Profile(Box::new(profile)))
    }

    /// The server tells each place by itself. Here each thing is told once.
    fn belongings_everywhere(&mut self) -> Result<Vec<Belonging>> {
        const PLACES: [fn(&mut Belonging) -> &mut u32; 5] = [
            |one| &mut one.inventory,
            |one| &mut one.store_inbox,
            |one| &mut one.stash,
            |one| &mut one.depot,
            |one| &mut one.inbox,
        ];
        let mut things = std::collections::BTreeMap::new();
        for place in PLACES {
            for _ in 0..self.input.u16()? {
                let (item, tier) = self.kind()?;
                let one = things.entry((item, tier)).or_insert(Belonging { item, tier, ..Belonging::default() });
                let amount = place(one);
                *amount = amount.saturating_add(self.input.u32()?);
            }
        }
        Ok(things.into_values().collect())
    }
}
