// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked on the map of the Cyclopedia.

use crate::bytes::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasRequest {
    /// Other points of interest for this subarea.
    ResetPoints(u16),
    /// Gold for the creatures of an area to come back sooner.
    Donate { area: u16, gold: u32 },
    /// What was found in this subarea.
    ShowPoints(u16),
}

impl AtlasRequest {
    pub(super) fn write(self) -> Output {
        let kind = |kind: u8| Output::default().u8(0xDB).u8(kind);
        match self {
            Self::ResetPoints(subarea) => kind(0).u16(subarea),
            Self::Donate { area, gold } => kind(1).u16(area).u32(gold),
            Self::ShowPoints(subarea) => kind(2).u16(subarea),
        }
    }
}
