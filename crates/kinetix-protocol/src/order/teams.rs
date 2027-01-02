// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about the teams that players make to do something together.

use crate::bytes::Output;
use crate::message::{AT_ONCE, TeamGoal, TeamStatus, TeamTerms, UNSET};

/// The teams are known by the number of the character that leads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamRequest {
    /// The team of the player.
    Own,
    Unlist,
    Judge {
        character: u32,
        status: TeamStatus,
    },
    /// Lists a team, or changes the one that is listed.
    List {
        terms: TeamTerms,
        brings_party: bool,
    },
    All,
    Join(u32),
    Leave(u32),
}

impl TeamRequest {
    pub(super) fn write(&self) -> Output {
        let own = |kind: u8| Output::default().u8(0x2C).u8(kind);
        let other = |kind: u8| Output::default().u8(0x2D).u8(kind);
        match *self {
            Self::Own => own(0),
            Self::Unlist => own(1),
            Self::Judge { character, status } => own(2).u32(character).u8(status as u8),
            Self::List { terms, brings_party } => {
                let begun = own(3).u16(terms.levels.0).u16(terms.levels.1).u8(terms.vocations);
                let begun = begun.u16(terms.size.unwrap_or(UNSET)).u16(terms.places.unwrap_or(UNSET));
                let begun = begun.u8(brings_party.into()).u32(terms.starts.unwrap_or(AT_ONCE));
                match terms.goal {
                    TeamGoal::Boss(boss) => begun.u8(1).u16(boss),
                    TeamGoal::Hunt(area, part) => begun.u8(2).u16(area).u16(part),
                    TeamGoal::Quest(quest) => begun.u8(3).u16(quest),
                    TeamGoal::Other => begun.u8(4),
                }
            }
            Self::All => other(0),
            Self::Join(leader) => other(1).u32(leader),
            Self::Leave(leader) => other(2).u32(leader),
        }
    }
}
