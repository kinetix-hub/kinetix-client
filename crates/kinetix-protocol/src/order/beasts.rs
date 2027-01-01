// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked of the bestiary.

use crate::bytes::Output;

/// More than the bestiary has.
const MOST_RACES: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeastRequest {
    /// The classes, and the charms of the character.
    Open,
    /// The creatures of a class.
    Class(String),
    /// These creatures, as far as the character knows them.
    Races(Vec<u16>),
    Show(u16),
    /// Keeps it in sight at the side, or no longer.
    Follow {
        race: u16,
        on: bool,
    },
}

impl BeastRequest {
    pub(super) fn write(&self) -> Output {
        let code = |code| Output::default().u8(code);
        match self {
            Self::Open => code(0xE1),
            Self::Class(name) => code(0xE2).u8(0).text(name),
            Self::Races(races) => {
                let races = races.get(..MOST_RACES).unwrap_or(races);
                races.iter().fold(code(0xE2).u8(1).u16(races.len() as u16), |out, race| out.u16(*race))
            }
            Self::Show(race) => code(0xE3).u16(*race),
            Self::Follow { race, on } => code(0x2A).u16(*race).u8((*on).into()),
        }
    }
}
