// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character does by itself. Each part looks at the game and says what it would do; the arbiter chooses. It has
//! no screen, no network and no clock: moments are milliseconds told by who uses it, and what it decides leaves by the
//! same queue as what the player does.

mod arbiter;
mod areas;
mod combat;
mod healing;
mod hunt;
mod potions;
mod route;
mod routine;
mod supplies;
mod town;
mod view;

pub use arbiter::{Bot, Doing};
pub use combat::{AttackRow, Combat, Prefers, hits_many, is_attack, is_stance};
pub use healing::{Friends, Healing, Limit, PotionRow, SpellRow, Support, Use, Watched, When, fits};
pub use hunt::{Act, Ended, Hunt, Hunter, Land, Phase, Ready};
pub use potions::{POTIONS, Potion, potion};
pub use route::{LONGEST_LABEL, LONGEST_TEXT, LONGEST_WAIT, MOST_STEPS, Recorder, Step};
pub use routine::{
    COINS, Chore, Corpse, DUMMIES, Exercise, PILE, Pile, Reach, Routine, Training, is_far, trains, weapons,
};
pub use supplies::{MOST_SUPPLIES, Supplies, Supply};
pub use town::{Bag, Deal, Deed, Inside, Town, Ware, Words};
pub use view::{Field, Friend, Game, Monster, Obstacle, Target, View};

#[cfg(test)]
mod tests;
