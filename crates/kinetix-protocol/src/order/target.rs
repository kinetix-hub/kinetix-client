// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How an order points to a place, a thing or someone.

use kinetix_core::Position;

use crate::bytes::Output;

/// Where a spell goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Aim {
    /// Where the character looks, or wherever the spell goes by itself.
    #[default]
    Ahead,
    /// Chosen with the crosshair.
    Chosen(Position),
    /// Where the pointer was.
    Pointed(Position),
    /// Who is attacked.
    Target,
    Own,
}

impl Aim {
    pub(super) fn write(self, out: Output) -> Output {
        let to = |out: Output, at: Position| out.u16(at.x).u16(at.y).u8(at.z);
        match self {
            Self::Ahead => out.u8(0),
            Self::Chosen(at) => to(out.u8(1), at),
            Self::Pointed(at) => to(out.u8(2), at),
            Self::Target => out.u8(3),
            Self::Own => out.u8(4),
        }
    }
}

/// Where a thing is, or goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// The index is not used by where something goes to.
    Tile { at: Position, index: u8 },
    /// One of the places of the body. Zero is the one where it fits.
    Worn(u8),
    /// In a container that is open.
    Inside { container: u8, slot: u8 },
    /// Among what the search found in the locker.
    Found { in_inbox: bool, place: u8 },
}

/// A thing, as the client points to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub spot: Spot,
    /// Of the item, or `CREATURE`.
    pub id: u16,
}

/// The number of every creature, when it is pointed to as a thing of a tile.
pub const CREATURE: u16 = 0x63;
/// In the place of a coordinate, what is not on the map.
const NOT_ON_MAP: u16 = 0xFFFF;
const CONTAINER: u16 = 0x40;
const FOUND: u16 = 0x20;

impl Spot {
    pub(super) fn write(self, out: Output) -> Output {
        match self {
            Self::Tile { at, .. } => out.u16(at.x).u16(at.y).u8(at.z),
            Self::Worn(slot) => out.u16(NOT_ON_MAP).u16(slot.into()).u8(0),
            Self::Inside { container, slot } => out.u16(NOT_ON_MAP).u16(CONTAINER | u16::from(container)).u8(slot),
            Self::Found { in_inbox, place } => out.u16(NOT_ON_MAP).u16(FOUND | u16::from(in_inbox)).u8(place),
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::Tile { index, .. } => index,
            Self::Worn(_) => 0,
            Self::Inside { slot, .. } => slot,
            Self::Found { place, .. } => place,
        }
    }
}

impl Target {
    pub(super) fn write(self, out: Output) -> Output {
        self.spot.write(out).u16(self.id).u8(self.spot.index())
    }
}
