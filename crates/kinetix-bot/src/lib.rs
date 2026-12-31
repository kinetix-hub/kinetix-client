// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character does by itself. Each part looks at the game and says what it would do; the arbiter chooses. It has
//! no screen, no network and no clock: moments are milliseconds told by who uses it, and what it decides leaves by the
//! same queue as what the player does.

mod arbiter;
mod healing;
mod potions;
mod view;

pub use arbiter::{Bot, Doing};
pub use healing::{Friends, Healing, Limit, PotionRow, SpellRow, Support, Use, Watched, When, fits};
pub use potions::{POTIONS, Potion, potion};
pub use view::{Friend, Game, Obstacle, View};

#[cfg(test)]
mod tests;
