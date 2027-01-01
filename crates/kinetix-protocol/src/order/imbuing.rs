// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done at the shrine where magic is put in things.

use super::Target;
use crate::bytes::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImbuingRequest {
    /// To be told, from now on, of the imbuements of what is worn.
    Follow(bool),
    /// To put this thing on the shrine.
    Choose(Target),
    /// To imbue a scroll instead.
    Scrolls,
    Imbue {
        place: u8,
        number: u32,
    },
    /// To take away the one that is in a place.
    Clear(u8),
    Close,
}

impl ImbuingRequest {
    pub(super) fn write(self) -> Output {
        let code = |code: u8| Output::default().u8(code);
        match self {
            Self::Follow(follows) => code(0x60).u8(follows.into()),
            Self::Choose(target) => target.write(code(0xB2).u8(1)),
            Self::Scrolls => code(0xB2).u8(2),
            Self::Imbue { place, number } => code(0xD5).u8(place).u32(number),
            Self::Clear(place) => code(0xD6).u8(place),
            Self::Close => code(0xD7),
        }
    }
}
