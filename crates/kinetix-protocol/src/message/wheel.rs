// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Wheel of Destiny of a character, and what came of its gems.

use super::{Input, Message, MessageProblem, Result};

/// How many slices the wheel has.
pub const SLICES: usize = 36;
/// How many vessels there are for gems.
pub const VESSELS: usize = 8;

/// What the player can do with the points of a wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WheelAccess {
    #[default]
    Look,
    Change,
    /// Away from a temple points only go in.
    Add,
}

/// A gem that was revealed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WheelGem {
    pub id: u16,
    pub is_locked: bool,
    /// From 0 to 2, lesser to greater: it has one more mod for each.
    pub quality: u8,
    /// Two basic mods and a supreme one. Those that the quality does not have are zero.
    pub mods: [u8; 3],
}

impl WheelGem {
    /// The mods it has: those of the third place are supreme.
    pub fn mods(&self) -> impl Iterator<Item = u8> + '_ {
        self.mods.iter().take(usize::from(self.quality) + 1).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wheel {
    pub access: WheelAccess,
    /// From 1 to 5: knight, paladin, sorcerer, druid and monk.
    pub vocation: u8,
    pub level_points: u16,
    /// Those of scrolls, shrines and tasks.
    pub extra_points: u16,
    pub slices: [u16; SLICES],
    /// Things that gave points when used, and how many.
    pub scrolls: Vec<(u16, u8)>,
    /// The points of the two shrines were earned.
    pub has_shrines: bool,
    /// Points bought with those of hunting tasks.
    pub bought: u16,
    /// The gem in each vessel.
    pub vessels: [Option<u16>; VESSELS],
    pub gems: Vec<WheelGem>,
    /// The grade of each mod that has one, from 0 to 3.
    pub basic_grades: Vec<(u8, u8)>,
    pub supreme_grades: Vec<(u8, u8)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::large_enum_variant, reason = "the message keeps it in a box")]
pub enum WheelNews {
    /// `None` when that character has no wheel to show.
    Told { player: u32, wheel: Option<Wheel> },
    /// A gem came of an unrevealed one.
    Revealed(u16),
    /// What a gem would be after its mods are drawn again.
    Reshaped { quality: u8, mods: [u8; 3] },
}

impl Input<'_> {
    pub(super) fn wheel(&mut self) -> Result<Message> {
        let player = self.u32()?;
        let wheel = if self.flag()? { Some(self.own_wheel()?) } else { None };
        Ok(Message::Wheel(Box::new(WheelNews::Told { player, wheel })))
    }

    fn own_wheel(&mut self) -> Result<Wheel> {
        let access = match self.u8()? {
            0 => WheelAccess::Look,
            1 => WheelAccess::Change,
            2 => WheelAccess::Add,
            value => return Err(MessageProblem::Value { what: "what can be done with a wheel", value: value.into() }),
        };
        let vocation = match self.u8()? {
            vocation @ 1..=5 => vocation,
            value => return Err(MessageProblem::Value { what: "the vocation of a wheel", value: value.into() }),
        };
        let (level_points, extra_points) = (self.u16()?, self.u16()?);
        let mut slices = [0; SLICES];
        for slice in &mut slices {
            *slice = self.u16()?;
        }
        let scrolls = (0..self.u16()?).map(|_| Ok((self.u16()?, self.u8()?))).collect::<Result<_>>()?;
        let (has_shrines, bought) = (self.flag()?, self.u16()?);
        // The first vessel is the highest bit.
        let filled = self.u8()?;
        let mut vessels = [None; VESSELS];
        for (place, vessel) in vessels.iter_mut().enumerate() {
            if filled & (0x80 >> place) != 0 {
                *vessel = Some(self.u16()?);
            }
        }
        let gems = (0..self.u16()?).map(|_| self.wheel_gem()).collect::<Result<_>>()?;
        Ok(Wheel {
            access,
            vocation,
            level_points,
            extra_points,
            slices,
            scrolls,
            has_shrines,
            bought,
            vessels,
            gems,
            basic_grades: self.grades()?,
            supreme_grades: self.grades()?,
        })
    }

    fn wheel_gem(&mut self) -> Result<WheelGem> {
        let (id, is_locked) = (self.u16()?, self.flag()?);
        let (quality, mods) = self.gem_mods()?;
        Ok(WheelGem { id, is_locked, quality, mods })
    }

    fn gem_mods(&mut self) -> Result<(u8, [u8; 3])> {
        let quality = match self.u8()? {
            quality @ 0..=2 => quality,
            value => return Err(MessageProblem::Value { what: "the quality of a gem", value: value.into() }),
        };
        let mut mods = [0; 3];
        for place in mods.iter_mut().take(usize::from(quality) + 1) {
            *place = self.u8()?;
        }
        Ok((quality, mods))
    }

    fn grades(&mut self) -> Result<Vec<(u8, u8)>> {
        let grade = |input: &mut Self| match (input.u8()?, input.u8()?) {
            (of, grade @ 0..=3) => Ok((of, grade)),
            (_, value) => Err(MessageProblem::Value { what: "the grade of a mod", value: value.into() }),
        };
        (0..self.u8()?).map(|_| grade(self)).collect()
    }

    /// What came of a gem.
    pub(super) fn gem_news(&mut self) -> Result<Message> {
        let news = match self.u8()? {
            0 => WheelNews::Revealed(self.u16()?),
            1 => {
                let (quality, mods) = self.gem_mods()?;
                WheelNews::Reshaped { quality, mods }
            }
            value => return Err(MessageProblem::Value { what: "what came of a gem", value: value.into() }),
        };
        Ok(Message::Wheel(Box::new(news)))
    }
}
