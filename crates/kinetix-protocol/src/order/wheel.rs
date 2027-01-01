// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about the Wheel of Destiny and its gems.

use crate::bytes::Output;
use crate::message::{SLICES, VESSELS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WheelRequest {
    /// The wheel of a character.
    Ask(u32),
    /// The points of each slice, and the gem in each vessel.
    Apply {
        slices: [u16; SLICES],
        vessels: [Option<u16>; VESSELS],
    },
    Gem(GemRequest),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemRequest {
    /// It becomes fragments.
    Dismantle(u16),
    /// One of this quality, from 0 to 2.
    Reveal(u8),
    /// The mod that was drawn for this place of a gem stays.
    Accept { gem: u16, place: u8 },
    /// Keeps it from being dismantled, or no longer.
    Lock(u16),
    /// The next grade of a mod.
    Improve { is_supreme: bool, number: u8 },
    /// Draws another mod for this place of a gem.
    Reshape { gem: u16, place: u8 },
}

impl WheelRequest {
    pub(super) fn write(&self) -> Output {
        match self {
            Self::Ask(player) => Output::default().u8(0x61).u32(*player),
            Self::Apply { slices, vessels } => {
                let points = slices.iter().fold(Output::default().u8(0x62), |out, points| out.u16(*points));
                let marks = (0..).zip(vessels).filter(|(_, gem)| gem.is_some());
                let filled = marks.fold(0, |all, (place, _): (u32, _)| all | (0x80_u8 >> place));
                vessels.iter().flatten().fold(points.u8(filled), |out, gem| out.u16(*gem))
            }
            Self::Gem(request) => request.write(),
        }
    }
}

impl GemRequest {
    fn write(self) -> Output {
        let act = |kind: u8| Output::default().u8(0xE7).u8(kind);
        match self {
            Self::Dismantle(gem) => act(0).u16(gem),
            Self::Reveal(quality) => act(1).u8(quality),
            Self::Accept { gem, place } => act(2).u16(gem).u8(place),
            Self::Lock(gem) => act(3).u16(gem),
            // The supreme ones come first here.
            Self::Improve { is_supreme, number } => act(4).u8((!is_supreme).into()).u8(number),
            Self::Reshape { gem, place } => act(5).u16(gem).u8(place),
        }
    }
}
