// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done with the preys of the character.

use crate::bytes::Output;
use crate::message::PreyRenewal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreyRequest {
    /// A new list of creatures, which costs gold when it is not free.
    List,
    /// Another bonus for the same creature, for wildcards.
    Bonus,
    /// One of the list, by its place in it.
    Choose(u8),
    /// To choose any creature, for wildcards.
    Any,
    ChooseAny(u16),
    Renew(PreyRenewal),
}

impl PreyRequest {
    pub(super) fn write(self, slot: u8) -> Output {
        let action = |action: u8| Output::default().u8(0xEB).u8(slot).u8(action);
        match self {
            Self::List => action(0),
            Self::Bonus => action(1),
            Self::Choose(index) => action(2).u8(index),
            Self::Any => action(3),
            Self::ChooseAny(race) => action(4).u16(race),
            Self::Renew(renewal) => action(5).u8(renewal.number()),
        }
    }
}
