// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character learned about its weapons. Perks are told by their level and by their place in it, from 0.

use super::{Input, Message, Result};

/// A perk that was turned into another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShapedPerk {
    pub at: (u8, u8),
    /// The number of what it gives now.
    pub option: u16,
    /// From 0 to 10.
    pub rank: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeaponSkill {
    pub weapon: u16,
    pub experience: u32,
    pub picked: Vec<(u8, u8)>,
    pub shaped: Vec<ShapedPerk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProficiencyNews {
    /// The weapon in the hand, if there is one.
    Held {
        weapon: Option<u16>,
        experience: u32,
        /// It has a level without a perk.
        may_pick: bool,
    },
    Weapon(WeaponSkill),
    /// What a perk can be changed for.
    Offers {
        weapon: u16,
        offers: Vec<ShapedPerk>,
    },
}

impl Input<'_> {
    pub(super) fn held_weapon(&mut self) -> Result<Message> {
        let weapon = Some(self.u16()?).filter(|&weapon| weapon != 0);
        let news = ProficiencyNews::Held { weapon, experience: self.u32()?, may_pick: self.flag()? };
        Ok(Message::Proficiency(Box::new(news)))
    }

    pub(super) fn weapon_skill(&mut self) -> Result<Message> {
        let (weapon, experience) = (self.u16()?, self.u32()?);
        let picked = (0..self.u8()?).map(|_| Ok((self.u8()?, self.u8()?))).collect::<Result<_>>()?;
        let shaped = (0..self.u8()?).map(|_| {
            let at = (self.u8()?, self.u8()?);
            Ok(ShapedPerk { at, option: self.u16()?, rank: self.u8()? })
        });
        let shaped = shaped.collect::<Result<_>>()?;
        let skill = WeaponSkill { weapon, experience, picked, shaped };
        Ok(Message::Proficiency(Box::new(ProficiencyNews::Weapon(skill))))
    }

    pub(super) fn perk_offers(&mut self) -> Result<Message> {
        let (weapon, at) = (self.u16()?, (self.u8()?, self.u8()?));
        let offers = (0..self.u8()?).map(|_| Ok(ShapedPerk { at, option: self.u16()?, rank: self.u8()? }));
        let offers = offers.collect::<Result<_>>()?;
        Ok(Message::Proficiency(Box::new(ProficiencyNews::Offers { weapon, offers })))
    }
}
