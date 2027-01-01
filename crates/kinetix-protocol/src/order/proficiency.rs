// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done about what the character learned of its weapons.

use crate::bytes::Output;

/// What is done to a perk that is picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerkWork {
    /// It becomes another one.
    Shape,
    Refine,
    Maximise,
    /// Others are offered in its place.
    Reshape,
    /// One of the offers, from 0. To take none, nothing is said.
    Take(u8),
    /// It becomes what it was.
    Clear,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProficiencyRequest {
    Show(u16),
    /// Every weapon that the character learned something of.
    ShowAll,
    /// Takes the place of all the perks that were picked. With none, they are all given up.
    Pick {
        weapon: u16,
        perks: Vec<(u8, u8)>,
    },
    Work {
        weapon: u16,
        perk: (u8, u8),
        work: PerkWork,
    },
}

impl ProficiencyRequest {
    pub(super) fn write(&self) -> Output {
        let act = |kind: u8| Output::default().u8(0xB3).u8(kind);
        match self {
            Self::Show(weapon) => act(0).u16(*weapon),
            Self::ShowAll => act(1),
            Self::Pick { weapon, perks } if perks.is_empty() => act(2).u16(*weapon),
            Self::Pick { weapon, perks } => {
                let count = u8::try_from(perks.len()).unwrap_or(u8::MAX);
                let head = act(3).u16(*weapon).u8(count);
                let perks = perks.iter().take(count.into());
                perks.fold(head, |output, (level, place)| output.u8(*level).u8(*place))
            }
            Self::Work { weapon, perk: (level, place), work } => {
                let of = |kind| act(kind).u16(*weapon).u8(*level).u8(*place);
                match work {
                    PerkWork::Shape => of(4),
                    PerkWork::Refine => of(5),
                    PerkWork::Maximise => of(6),
                    PerkWork::Reshape => of(7),
                    PerkWork::Take(which) => of(8).u8(*which),
                    PerkWork::Clear => of(9),
                }
            }
        }
    }
}
