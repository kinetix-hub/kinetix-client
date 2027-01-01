// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The numbers of the character in its pages.

use kinetix_protocol::{General, Player, Skills};
use kinetix_ui::Value;

use crate::character;

/// The same lines as in the window of the skills.
pub fn numbers(page: &General) -> Value {
    let (capacity, own_capacity, free_capacity) = page.capacity;
    let player = Player {
        health: page.health.0,
        most_health: page.health.1,
        free_capacity,
        experience: page.experience,
        level: page.level,
        progress: page.progress,
        rates: page.rates,
        mana: page.mana.0,
        most_mana: page.mana.1,
        soul: page.soul,
        stamina: page.stamina,
        base_speed: page.speed.1,
        food: page.food,
        offline_training: page.training,
        ..Player::default()
    };
    let skills =
        Skills { magic: page.magic, others: page.skills, capacity: (capacity, own_capacity), ..Skills::default() };
    Value::map(character::numbers(&player, &skills, page.speed.0))
}
