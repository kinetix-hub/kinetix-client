// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked of the bestiary, of its charms and of the bosses.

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
    /// Unlocks a charm, or makes it better.
    ImproveCharm(u8),
    /// Turns a charm against a creature.
    AssignCharm {
        charm: u8,
        race: u16,
    },
    /// Takes it from its creature, for gold.
    RemoveCharm(u8),
    /// Gives all the points back, for gold.
    ResetCharms,
    /// Every boss.
    OpenBosses,
    /// The bosses that the character gets more from.
    OpenBossPlaces,
    /// Puts a boss in a place, from 1, or takes out the one that is there, with a 0.
    ChooseBoss {
        place: u8,
        race: u16,
    },
    /// Only who leads the team. The number is the one of the question.
    FightBoss {
        question: u32,
        level: u16,
    },
    /// Any player of the team, and the question closes for all.
    LeaveBoss(u32),
    /// Shows another difficulty to the team.
    ChooseDifficulty {
        question: u32,
        level: u16,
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
            Self::ImproveCharm(charm) => code(0xE4).u8(0).u8(*charm),
            Self::AssignCharm { charm, race } => code(0xE4).u8(1).u8(*charm).u16(*race),
            Self::RemoveCharm(charm) => code(0xE4).u8(2).u8(*charm),
            Self::ResetCharms => code(0xE4).u8(3),
            Self::OpenBosses => code(0xAE),
            Self::OpenBossPlaces => code(0xAF),
            Self::ChooseBoss { place, race } => code(0xB0).u8(*place).u32((*race).into()),
            Self::FightBoss { question, level } => code(0xC2).u32(*question).u8(0).u16(*level),
            Self::LeaveBoss(question) => code(0xC2).u32(*question).u8(1),
            Self::ChooseDifficulty { question, level } => code(0xC2).u32(*question).u8(2).u16(*level),
        }
    }
}
