// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The numbers of the player itself.

use super::{MessageProblem, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Player {
    pub health: u32,
    pub most_health: u32,
    /// In hundredths of an ounce.
    pub free_capacity: u32,
    pub experience: u64,
    pub level: u16,
    /// Of the way to the next level, in hundredths of a percent.
    pub progress: u16,
    pub rates: Rates,
    pub mana: u32,
    pub most_mana: u32,
    pub soul: u8,
    /// In minutes.
    pub stamina: u16,
    pub base_speed: u16,
    /// In seconds.
    pub food: u16,
    /// In minutes.
    pub offline_training: u16,
    /// What is left of the magic shield, and the whole of it.
    pub mana_shield: (u32, u32),
}

/// How much experience hunting gives, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rates {
    pub base: u16,
    pub low_level: u16,
    pub store: Boost,
    /// The store has that boost for sale now.
    pub is_sold: bool,
    pub daily: Boost,
    pub calendar: u16,
    /// Of all the others together.
    pub stamina: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Boost {
    pub percent: u16,
    pub seconds: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Skill {
    /// With everything that changes it.
    pub level: u16,
    pub base: u16,
    /// The base with what loyalty adds.
    pub loyal: u16,
    /// Of the way to the next one, in hundredths of a percent.
    pub progress: u16,
}

/// The skills and what the character does in a fight. Fractions are parts of one: 0.05 is 5%.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skills {
    pub magic: Skill,
    /// Fist, club, sword, axe, distance, shielding and fishing.
    pub others: [Skill; 7],
    /// What is added to the magic of an element.
    pub magic_of: Vec<(u8, i16)>,
    /// All that can be carried, and the same without what adds to it. In hundredths of an ounce.
    pub capacity: (u32, u32),
    pub flat_bonus: u16,
    /// With its element.
    pub attack: (u16, u8),
    /// How much of the attack is of another element, and which.
    pub converted: (f64, u8),
    pub life_leech: f64,
    pub mana_leech: f64,
    pub critical_chance: f64,
    pub critical_damage: f64,
    pub onslaught: f64,
    pub defense: u16,
    pub armor: u16,
    pub mantra: u16,
    pub mitigation: f64,
    pub dodge: f64,
    pub reflection: u16,
    /// By element.
    pub resistances: Vec<(u8, f64)>,
    pub momentum: f64,
    pub transcendence: f64,
    pub amplification: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Standing {
    pub has_premium: bool,
    pub vocation: u8,
    /// Its vocation has the magic shield, whether it is on or not.
    pub has_shield: bool,
    /// It may choose preys: it is not a beginner anymore.
    pub has_prey: bool,
}

/// What only a monk has, told one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Monk {
    Harmony(u8),
    IsSerene(bool),
    /// The spell of the virtue that it follows.
    Virtue(Option<u16>),
}

impl Input<'_> {
    pub(super) fn standing(&mut self) -> Result<Standing> {
        let has_premium = self.flag()?;
        // Until when.
        self.u32()?;
        let vocation = self.u8()?;
        let has_prey = self.flag()?;
        // ASSUMED(15.40): the spells are taken from here when there are bars for them.
        for _ in 0..self.u16()? {
            self.u16()?;
        }
        Ok(Standing { has_premium, vocation, has_shield: self.flag()?, has_prey })
    }

    pub(super) fn monk(&mut self) -> Result<Monk> {
        Ok(match self.u8()? {
            0 => Monk::Harmony(self.u8()?),
            1 => Monk::IsSerene(self.flag()?),
            2 => {
                let mut virtue = None;
                for _ in 0..self.u8()? {
                    virtue = Some(self.u16()?);
                }
                Monk::Virtue(virtue)
            }
            value => return Err(MessageProblem::Value { what: "the state of a monk", value: value.into() }),
        })
    }

    pub(super) fn player(&mut self) -> Result<Player> {
        let mut player = Player {
            health: self.u32()?,
            most_health: self.u32()?,
            free_capacity: self.u32()?,
            experience: self.u64()?,
            level: self.u16()?,
            progress: self.u16()?,
            ..Player::default()
        };
        player.rates.base = self.u16()?;
        player.rates.low_level = self.u16()?;
        player.rates.store.percent = self.u16()?;
        player.rates.stamina = self.u16()?;
        (player.mana, player.most_mana, player.soul) = (self.u32()?, self.u32()?, self.u8()?);
        (player.stamina, player.base_speed) = (self.u16()?, self.u16()?);
        (player.food, player.offline_training) = (self.u16()?, self.u16()?);
        player.rates.store.seconds = self.u16()?;
        player.rates.is_sold = self.flag()?;
        player.mana_shield = (self.u32()?, self.u32()?);
        player.rates.daily = Boost { percent: self.u16()?, seconds: self.u16()? };
        player.rates.calendar = self.u16()?;
        Ok(player)
    }

    pub(super) fn skills(&mut self) -> Result<Skills> {
        let mut skills = Skills { magic: self.skill()?, ..Skills::default() };
        for skill in &mut skills.others {
            *skill = self.skill()?;
        }
        for _ in 0..self.u8()? {
            skills.magic_of.push((self.u8()?, self.u16()?.cast_signed()));
        }
        skills.capacity = (self.u32()?, self.u32()?);
        skills.flat_bonus = self.u16()?;
        skills.attack = (self.u16()?, self.u8()?);
        skills.converted = (self.decimal()?, self.u8()?);
        (skills.life_leech, skills.mana_leech) = (self.decimal()?, self.decimal()?);
        (skills.critical_chance, skills.critical_damage) = (self.decimal()?, self.decimal()?);
        skills.onslaught = self.decimal()?;
        (skills.defense, skills.armor, skills.mantra) = (self.u16()?, self.u16()?, self.u16()?);
        (skills.mitigation, skills.dodge) = (self.decimal()?, self.decimal()?);
        skills.reflection = self.u16()?;
        for _ in 0..self.u8()? {
            skills.resistances.push((self.u8()?, self.decimal()?));
        }
        (skills.momentum, skills.transcendence) = (self.decimal()?, self.decimal()?);
        skills.amplification = self.decimal()?;
        Ok(skills)
    }

    fn skill(&mut self) -> Result<Skill> {
        Ok(Skill { level: self.u16()?, base: self.u16()?, loyal: self.u16()?, progress: self.u16()? })
    }
}
