// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done in the task board.

use crate::bytes::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRequest {
    ShowBounties,
    ShowWeek,
    ShowShop,
    ChooseBounties {
        difficulty: u8,
        is_elite: bool,
    },
    Reroll,
    ClaimReroll,
    /// To hunt one of those offered.
    Select(u8),
    ClaimReward,
    /// One of the gifts of the talisman.
    Upgrade(u8),
    Deliver(u8),
    ChooseWeek(u8),
    /// By its place in the shop.
    Buy(u16),
    OpenPlace,
    /// `race` is `None` to take away who is there.
    SetPlace {
        place: u16,
        race: Option<u16>,
        is_wanted: bool,
    },
}

impl TaskRequest {
    pub(super) fn write(self) -> Output {
        let action = |action: u8| Output::default().u8(0x5F).u8(action);
        match self {
            Self::ShowBounties => action(0),
            Self::ShowWeek => action(1),
            Self::ChooseBounties { difficulty, is_elite } => action(2).u8(difficulty).u8(is_elite.into()),
            Self::Reroll => action(3),
            Self::ClaimReroll => action(4),
            Self::Select(index) => action(5).u8(index),
            Self::ClaimReward => action(6),
            Self::Upgrade(gift) => action(7).u8(gift),
            Self::Deliver(index) => action(8).u8(index),
            Self::ChooseWeek(difficulty) => action(9).u8(difficulty),
            Self::ShowShop => action(10),
            Self::Buy(index) => action(11).u16(index),
            Self::OpenPlace => action(12),
            Self::SetPlace { place, race: None, is_wanted } => action(if is_wanted { 13 } else { 14 }).u16(place),
            Self::SetPlace { place, race: Some(race), is_wanted } => {
                action(if is_wanted { 15 } else { 16 }).u16(place).u16(race)
            }
        }
    }
}
