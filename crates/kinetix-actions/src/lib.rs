// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The only way to act in the game. Keys, addons and the bot ask here; what leaves is in order, never more than the
//! limit, and the player always comes first. It has no clock: moments are milliseconds told by who uses it.

mod legs;
mod queue;

pub use queue::{Asker, Queue};
