// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done at the forge.

use crate::bytes::Output;

/// How many deeds are in a page of the past.
const PAGE: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeRequest {
    Fuse {
        first: u16,
        tier: u8,
        second: u16,
        /// An exalted core for it to work more often.
        for_luck: bool,
        /// Another one not to lose the tier of the second.
        for_safety: bool,
    },
    FuseByConvergence {
        first: u16,
        tier: u8,
        second: u16,
    },
    Transfer {
        converges: bool,
        from: u16,
        tier: u8,
        to: u16,
    },
    /// Slivers of dust.
    MakeSlivers,
    /// An exalted core of slivers.
    MakeCore,
    RaiseLimit,
    /// A page of what was done before, from 0.
    Past(u16),
}

impl ForgeRequest {
    pub(super) fn write(self) -> Output {
        let act = |kind: u8| Output::default().u8(0xBF).u8(kind);
        match self {
            Self::Fuse { first, tier, second, for_luck, for_safety } => {
                act(0).u8(0).u16(first).u8(tier).u16(second).u8(for_luck.into()).u8(for_safety.into())
            }
            Self::FuseByConvergence { first, tier, second } => act(0).u8(1).u16(first).u8(tier).u16(second),
            Self::Transfer { converges, from, tier, to } => act(1).u8(converges.into()).u16(from).u8(tier).u16(to),
            Self::MakeSlivers => act(2),
            Self::MakeCore => act(3),
            Self::RaiseLimit => act(4),
            Self::Past(page) => Output::default().u8(0xC0).u16(page).u8(PAGE),
        }
    }
}
