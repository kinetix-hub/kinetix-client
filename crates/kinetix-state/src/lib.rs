// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server told, kept to be shown. Nothing here decides a rule of the game or knows about the screen.

mod chat;
mod containers;
mod creature;
mod error;
mod map;
mod state;
pub mod texts;
mod vips;

pub use chat::{Channel, Chat, Line, Tab, Time, Words};
pub use containers::{Containers, MOST_CONTAINERS, UNCOUNTED};
pub use creature::{Creature, Creatures};
pub use error::Mismatch;
pub use map::{Map, Thing};
pub use state::{Conditions, ItemOrder, State};
pub use texts::Tint;
pub use vips::Vips;
