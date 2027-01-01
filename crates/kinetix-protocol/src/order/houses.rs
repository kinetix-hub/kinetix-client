// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done with the houses in the Cyclopedia.

use crate::bytes::Output;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HouseRequest {
    /// How the houses of a town are. Without a name, the ones that the character has to do with.
    Show(String),
    Bid {
        house: u32,
        limit: u64,
    },
    MoveOut {
        house: u32,
        /// Seconds since 1970.
        date: u32,
    },
    Transfer {
        house: u32,
        date: u32,
        to: String,
        price: u64,
    },
    /// Stays, after it was leaving.
    Keep(u32),
    CancelTransfer(u32),
    Accept(u32),
    Reject(u32),
}

impl HouseRequest {
    pub(super) fn write(&self) -> Output {
        let kind = |kind: u8| Output::default().u8(0xAD).u8(kind);
        match self {
            Self::Show(town) => kind(0).text(town),
            Self::Bid { house, limit } => kind(1).u32(*house).u64(*limit),
            Self::MoveOut { house, date } => kind(2).u32(*house).u32(*date),
            Self::Transfer { house, date, to, price } => kind(3).u32(*house).u32(*date).text(to).u64(*price),
            Self::Keep(house) => kind(4).u32(*house),
            Self::CancelTransfer(house) => kind(5).u32(*house),
            Self::Accept(house) => kind(6).u32(*house),
            Self::Reject(house) => kind(7).u32(*house),
        }
    }
}
