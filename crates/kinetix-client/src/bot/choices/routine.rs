// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{Exercise, Routine, Training};
use kinetix_ui::Value;

use super::{Given, Rows, choice};

pub const TRAINING: &str = "training";
pub const EXERCISE: &str = "exercise";

pub fn first() -> Routine {
    Routine {
        eats: false,
        training: Training { is_on: false, from: 95, spell: None },
        exercise: Exercise { is_on: false, weapon: None },
        changes_coins: false,
        skins: false,
        stakes: false,
        returns: false,
    }
}

pub fn rows(routine: &Routine) -> Rows {
    let Routine { eats, training, exercise, changes_coins, skins, stakes, returns } = *routine;
    let plain = |name, is_on: bool| (name, Value::map([("on", is_on.into())]));
    let trains = [("on", training.is_on.into()), ("from", u32::from(training.from).into()), choice(training.spell)];
    vec![
        plain("food", eats),
        plain("coins", changes_coins),
        plain("skin", skins),
        plain("stake", stakes),
        plain("return", returns),
        (TRAINING, Value::map(trains)),
        (EXERCISE, Value::map([("on", exercise.is_on.into()), choice(exercise.weapon)])),
    ]
}

pub fn read(given: Given<'_>) -> Routine {
    let first = first();
    let from = given.number(TRAINING, "from", 1.0, 100.0).map_or(first.training.from, |from| from as u8);
    Routine {
        eats: given.is_on("food", "on"),
        training: Training { is_on: given.is_on(TRAINING, "on"), from, spell: given.choice(TRAINING) },
        exercise: Exercise { is_on: given.is_on(EXERCISE, "on"), weapon: given.choice(EXERCISE) },
        changes_coins: given.is_on("coins", "on"),
        skins: given.is_on("skin", "on"),
        stakes: given.is_on("stake", "on"),
        returns: given.is_on("return", "on"),
    }
}
