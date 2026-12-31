// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Where each kind of loot goes, as the player chose.

use super::{Message, Result};
use crate::bytes::Input;

/// The containers of one kind of loot. Each one is told by its type, and zero is for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LootPlace {
    pub kind: u8,
    /// Where it goes when it is looted.
    pub loot: u16,
    /// Where it goes when it is taken from the stash.
    pub obtain: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LootPlaces {
    /// Whether what has no place goes to the main container.
    pub uses_main: bool,
    pub places: Vec<LootPlace>,
}

impl Input<'_> {
    pub(super) fn loot_places(&mut self) -> Result<Message> {
        let (uses_main, count) = (self.flag()?, self.u8()?);
        let mut place = || Ok(LootPlace { kind: self.u8()?, loot: self.u16()?, obtain: self.u16()? });
        let places = (0..count).map(|_| place()).collect::<Result<_>>()?;
        Ok(Message::LootPlaces(LootPlaces { uses_main, places }))
    }
}
