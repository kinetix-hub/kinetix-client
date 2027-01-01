// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which page of the highscores is asked for.

use crate::bytes::Output;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighscoreRequest {
    /// From 1. `None` is the page where the character itself is.
    pub page: Option<u16>,
    pub category: u8,
    /// -1 for everyone.
    pub vocation: i32,
    /// Empty for all worlds, or `OWN` for the one of the character.
    pub world: String,
    pub kinds: Vec<u8>,
    /// -1 for all worlds.
    pub protection: i8,
    /// How many there are in a page.
    pub rows: u8,
}

impl HighscoreRequest {
    pub(super) fn write(&self) -> Output {
        let begun = Output::default().u8(0xB1).u8(self.page.is_none().into()).u8(self.category);
        let count = u8::try_from(self.kinds.len()).unwrap_or(u8::MAX);
        let begun = begun.u32(self.vocation.cast_unsigned()).text(&self.world).u8(count);
        let begun = self.kinds.iter().take(count.into()).fold(begun, |out, kind| out.u8(*kind));
        let begun = begun.u8(self.protection.cast_unsigned());
        let begun = if let Some(page) = self.page { begun.u16(page) } else { begun };
        begun.u8(self.rows)
    }
}
