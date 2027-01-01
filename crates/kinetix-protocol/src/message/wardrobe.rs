// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where the player chooses how somebody looks.

use kinetix_core::{Direction, Position};

use super::{Message, Outfit, Result};
use crate::bytes::Input;

/// Where an outfit, a mount or a familiar comes from.
// ASSUMED(15.40): the two that are not sold for coins go by what the official window explains of them, and the numbers
// by their order in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    Owned,
    /// The offer that sells it.
    Store(u32),
    Golden,
    Tokens,
}

/// Something that can be worn, ridden or called.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Garment {
    pub look: u16,
    pub name: String,
    /// The addons that the player has, one bit for each.
    pub addons: u8,
    pub source: Source,
}

/// Who is being dressed, and what only its window has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dressed {
    Own {
        /// Another mount at each time.
        any_mount: bool,
    },
    /// Nobody: something that is sold is tried on.
    TriedOutfit,
    TriedMount,
    Hireling(u32),
    /// What is sold for a hireling, with the looks of men and women that go together.
    TriedHireling(Vec<(u16, u16)>),
    Podium {
        pairs: Vec<(u16, u16)>,
        at: Position,
        id: u16,
        stack: u8,
        shows_podium: bool,
        shows_outfit: bool,
        direction: Direction,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wardrobe {
    /// With the mount, also of who walks.
    pub outfit: Outfit,
    pub familiar: u16,
    pub outfits: Vec<Garment>,
    pub mounts: Vec<Garment>,
    pub familiars: Vec<Garment>,
    pub rides: bool,
    pub dressed: Dressed,
}

/// A podium for a creature that the player knows well, and those that can be there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreaturePodium {
    /// What is there now.
    pub outfit: Outfit,
    pub race: u16,
    pub skins: Vec<Skin>,
    pub at: Position,
    pub id: u16,
    pub stack: u8,
    pub shows_podium: bool,
    pub shows_creature: bool,
    pub direction: Direction,
}

/// A creature that can be on a podium.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    pub race: u16,
    /// Only a boss comes with its name and its look. The others are in the files of the game.
    pub own: Option<(String, Outfit)>,
}

impl Input<'_> {
    pub(super) fn creature_podium(&mut self) -> Result<Message> {
        let (outfit, race, is_of_bosses) = (self.figure()?, self.u16()?, self.flag()?);
        let count = self.u16()?;
        let skin = |_| {
            let race = self.u16()?;
            let own = if is_of_bosses { Some((self.text()?, self.figure()?)) } else { None };
            Ok(Skin { race, own })
        };
        let skins = (0..count).map(skin).collect::<Result<_>>()?;
        Ok(Message::CreaturePodium(Box::new(CreaturePodium {
            outfit,
            race,
            skins,
            at: self.position()?,
            id: self.u16()?,
            stack: self.u8()?,
            shows_podium: self.flag()?,
            shows_creature: self.flag()?,
            direction: self.direction()?,
        })))
    }

    pub(super) fn wardrobe(&mut self) -> Result<Message> {
        let look = self.u16()?;
        let mut outfit = Outfit { look, ..Outfit::default() };
        if look != 0 {
            (outfit.colors, outfit.addons) = (self.colors()?, self.u8()?);
        }
        (outfit.mount, outfit.mount_colors) = (self.u16()?, self.colors()?);
        let familiar = self.u16()?;
        let (outfits, mounts) = (self.garments(true)?, self.garments(false)?);
        let familiars = self.garments(false)?;
        let used_for = self.u8()?;
        let rides = self.flag()?;
        let dressed = match used_for {
            0 => Dressed::Own { any_mount: self.flag()? },
            1 => Dressed::TriedOutfit,
            2 => Dressed::TriedMount,
            3 => Dressed::Hireling(self.u32()?),
            4 => Dressed::TriedHireling(self.pairs()?),
            5 => Dressed::Podium {
                pairs: self.pairs()?,
                at: self.position()?,
                id: self.u16()?,
                stack: self.u8()?,
                shows_podium: self.flag()?,
                shows_outfit: self.flag()?,
                direction: self.direction()?,
            },
            value => return Err(super::MessageProblem::Value { what: "a wardrobe", value: value.into() }),
        };
        let wardrobe = Wardrobe { outfit, familiar, outfits, mounts, familiars, rides, dressed };
        Ok(Message::Wardrobe(Box::new(wardrobe)))
    }

    fn garments(&mut self, have_addons: bool) -> Result<Vec<Garment>> {
        let count = self.u16()?;
        let garment = |_| {
            let (look, name) = (self.u16()?, self.text()?);
            let addons = if have_addons { self.u8()? } else { 0 };
            let source = match self.u8()? {
                0 => Source::Owned,
                1 => Source::Store(self.u32()?),
                2 => Source::Golden,
                _ => Source::Tokens,
            };
            Ok(Garment { look, name, addons, source })
        };
        (0..count).map(garment).collect()
    }

    fn pairs(&mut self) -> Result<Vec<(u16, u16)>> {
        let count = self.u16()?;
        (0..count).map(|_| Ok((self.u16()?, self.u16()?))).collect()
    }
}
