// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about the daily rewards and the calendar.

use crate::bytes::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardRequest {
    Open,
    Past,
    /// The gift of today. None of the gifts there are let the player choose things, which would follow.
    Take {
        at_shrine: bool,
    },
    /// The gift of a day of the calendar, from 0.
    TakeOfCalendar(u8),
}

impl RewardRequest {
    pub(super) fn write(self) -> Output {
        let code = |code: u8| Output::default().u8(code);
        match self {
            Self::Open => code(0xD8),
            Self::Past => code(0xD9),
            Self::Take { at_shrine } => code(0xDA).u8(at_shrine.into()).u8(0),
            Self::TakeOfCalendar(day) => code(0x5E).u8(day),
        }
    }
}
