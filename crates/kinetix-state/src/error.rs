// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Position;
use thiserror::Error;

/// The server talked about something that is not here. The session goes on, as in the official client, and what can be
/// kept is kept, but it means that both sides see different things.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Mismatch {
    #[error("the map has not come yet")]
    NoMap,
    #[error("{0:?} is out of sight")]
    OutOfSight(Position),
    #[error("there is nothing at {at:?}, place {index}")]
    NoThing { at: Position, index: u8 },
    #[error("there is no creature at {at:?}, place {index}")]
    NotACreature { at: Position, index: u8 },
    #[error("creature {0} is not known")]
    UnknownCreature(u32),
    #[error("creature {0} is not on the map")]
    CreatureNotOnMap(u32),
    #[error("creature {0} appeared in two places")]
    TwoPlaces(u32),
    #[error("container {0} is not open")]
    NoContainer(u8),
    #[error("there is nothing at place {index} of container {window}")]
    NothingInside { window: u8, index: u16 },
    #[error("too many creatures")]
    TooMany,
}
