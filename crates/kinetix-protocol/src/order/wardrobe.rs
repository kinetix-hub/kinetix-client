// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked to change how somebody looks.

use kinetix_core::{Direction, Position};

use super::Target;
use crate::bytes::Output;
use crate::message::Outfit;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WardrobeRequest {
    /// Asks for the window where the player chooses how to look.
    Open,
    /// The same, to see an outfit or a mount that is sold.
    Try(u16),
    Wear {
        outfit: Outfit,
        rides: bool,
        familiar: u16,
        any_mount: bool,
    },
    DressHireling {
        outfit: Outfit,
        creature: u32,
    },
    /// What a podium shows from now on.
    Show {
        outfit: Outfit,
        at: Position,
        id: u16,
        stack: u8,
        direction: Direction,
        shows_podium: bool,
    },
    /// Asks for the window of what a podium shows.
    OpenPodium(Target),
    /// The creature that a podium shows from now on. Race 0 leaves the one that is there.
    ShowCreature {
        race: u16,
        at: Position,
        id: u16,
        stack: u8,
        direction: Direction,
        shows_podium: bool,
        shows_creature: bool,
    },
    /// Gets on the mount, or off.
    Ride(bool),
}

impl WardrobeRequest {
    pub(super) fn write(&self) -> Output {
        let code = |code: u8| Output::default().u8(code);
        let worn =
            |kind: u8, outfit: &Outfit| code(0xD3).u8(kind).u16(outfit.look).bytes(&outfit.colors).u8(outfit.addons);
        match self {
            Self::Open => code(0xD2).u8(0),
            Self::Try(look) => code(0xD2).u8(1).u16(*look),
            Self::Wear { outfit, rides, familiar, any_mount } => {
                let mount = worn(0, outfit).u16(outfit.mount).bytes(&outfit.mount_colors);
                mount.u8((*rides).into()).u16(*familiar).u8((*any_mount).into())
            }
            Self::DressHireling { outfit, creature } => worn(1, outfit).u32(*creature),
            Self::Show { outfit, at, id, stack, direction, shows_podium } => {
                let place = worn(2, outfit).u16(at.x).u16(at.y).u8(at.z).u16(*id).u8(*stack);
                let mount = place.u16(outfit.mount).bytes(&outfit.mount_colors);
                mount.u8(*direction as u8).u8((*shows_podium).into())
            }
            Self::OpenPodium(what) => what.write(code(0x86)),
            Self::ShowCreature { race, at, id, stack, direction, shows_podium, shows_creature } => {
                let place = code(0x9F).u32((*race).into()).u16(at.x).u16(at.y).u8(at.z).u16(*id).u8(*stack);
                place.u8(*direction as u8).u8((*shows_podium).into()).u8((*shows_creature).into())
            }
            Self::Ride(rides) => code(0xD4).u8((*rides).into()),
        }
    }
}
