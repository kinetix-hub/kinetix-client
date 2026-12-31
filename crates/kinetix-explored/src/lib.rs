// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The part of the world that the player already saw: a color and a cost for each tile, in the files of the official
//! client; the marks on it; and the way from one tile to another. Knows nothing about the screen or the server.

mod chart;
mod file;
mod keeper;
mod marks;
mod path;

pub use chart::{Explored, Seen};
pub use marks::{ICONS, LONGEST_TEXT, Mark, Marks};
pub use path::{Route, find};

/// The cost of a tile that was never seen.
pub const UNKNOWN: u8 = 254;
/// The one of a tile where nobody walks.
pub const BLOCKED: u8 = 255;
/// The largest of the others.
pub const SLOWEST: u8 = 250;
