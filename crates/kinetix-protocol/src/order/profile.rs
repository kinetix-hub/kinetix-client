// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about a character: its pages in the Cyclopedia, and who may look closely at whom.

use crate::bytes::Output;

/// A page of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilePage {
    Base,
    General,
    /// These two come in parts, counted from 1.
    Deaths(u16),
    Kills(u16),
    Achievements,
    Belongings,
    Looks,
    Bought,
    Worn,
    Account,
    Titles,
    Offence,
    Defence,
    Miscellany,
}

/// How many deaths or kills are in a part.
const LINES: u16 = 20;

impl ProfilePage {
    /// How the server numbers it, here and in its answer.
    pub fn number(self) -> u8 {
        match self {
            Self::Base => 0,
            Self::General => 1,
            Self::Deaths(_) => 3,
            Self::Kills(_) => 4,
            Self::Achievements => 5,
            Self::Belongings => 6,
            Self::Looks => 7,
            Self::Bought => 8,
            Self::Worn => 9,
            Self::Account => 10,
            Self::Titles => 11,
            Self::Offence => 13,
            Self::Defence => 14,
            Self::Miscellany => 15,
        }
    }

    pub(super) fn write(self, player: u32) -> Output {
        let order = Output::default().u8(0xE5).u32(player).u8(self.number());
        match self {
            Self::Deaths(part) | Self::Kills(part) => order.u16(LINES).u16(part),
            _ => order,
        }
    }
}

/// Who may look closely at whom. The numbers are of players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectRequest {
    /// Lets the player look, without being asked.
    Invite(u32),
    Ask(u32),
    /// Answers a player who asked.
    Allow(u32),
    Look(u32),
    Revoke(u32),
    /// Lets everyone look, or no longer.
    AllowAll(bool),
}

impl InspectRequest {
    pub(super) fn write(self) -> Output {
        let order = Output::default().u8(0xCE);
        match self {
            Self::Invite(player) => order.u8(1).u32(player),
            Self::Ask(player) => order.u8(2).u32(player),
            Self::Allow(player) => order.u8(3).u32(player),
            Self::Look(player) => order.u8(4).u32(player),
            Self::Revoke(player) => order.u8(5).u32(player),
            Self::AllowAll(true) => order.u8(6),
            Self::AllowAll(false) => order.u8(7),
        }
    }
}
