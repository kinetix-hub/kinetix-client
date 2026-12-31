// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What every part of the client agrees on. Depends on nothing.

mod color;
mod effect;
mod item;
mod position;
mod sound;
mod view;
mod way;

pub use color::{OUTFIT_COLORS, light_color, outfit_color};
pub use effect::EffectSource;
pub use item::ItemParts;
pub use position::{Direction, FLOORS, GROUND_FLOOR, Position};
pub use sound::SoundSource;
pub use view::View;
pub use way::Way;
