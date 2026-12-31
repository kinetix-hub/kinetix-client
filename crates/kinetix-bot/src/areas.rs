// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which squares each attack hits, and how far it goes.

use kinetix_assets::Spell;
use kinetix_core::{Direction, Position};

/// Where an attack begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Center {
    /// Who is attacked.
    Target,
    /// The character, whatever is around it.
    Own,
    /// The squares ahead of the character.
    Ahead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    One,
    /// As far as `reach` to each side, without the corners: `sum` is the most that both sides make together. What is as
    /// near as `hole` is not hit.
    Round {
        reach: i32,
        sum: i32,
        hole: i32,
    },
    /// How many squares to each side of the middle, for each square ahead, and beside the character.
    Wave {
        beside: i32,
        ahead: &'static [i32],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub center: Center,
    /// How far the target can be.
    pub range: i32,
    form: Form,
}

/// The screen ends before anything farther.
const FAR: i32 = 7;

const fn round(center: Center, range: i32, reach: i32, sum: i32) -> Area {
    Area { center, range, form: Form::Round { reach, sum, hole: -1 } }
}

const fn around(reach: i32, sum: i32) -> Area {
    round(Center::Own, 0, reach, sum)
}

const fn wave(beside: i32, ahead: &'static [i32]) -> Area {
    Area { center: Center::Ahead, range: 0, form: Form::Wave { beside, ahead } }
}

const fn one(range: i32) -> Area {
    Area { center: Center::Target, range, form: Form::One }
}

// ASSUMED(15.40): the files of the game only have the radius of some. The squares and the distances are the ones of our
// server. Of the ones that jump from one to the next, all that the first jump can reach.
pub fn area_of(spell: &Spell) -> Area {
    if let Some(rune) = &spell.rune {
        return match rune.id {
            // Great fireball, avalanche, stone shower and thunderstorm.
            3191 | 3161 | 3175 | 3202 => round(Center::Target, FAR, 3, 4),
            // Explosion, and light stone shower.
            3200 => round(Center::Target, FAR, 1, 2),
            21351 => round(Center::Target, FAR, 1, 1),
            _ => one(FAR),
        };
    }
    match spell.words.as_str() {
        "exori" | "exori gran" | "exori scu" => around(1, 2),
        "exori mas" | "exevo mas san" => around(3, 4),
        "exevo gran mas flam" | "exevo gran mas frigo" => around(5, 5),
        "exevo gran mas tera" | "exevo gran mas vis" => around(6, 6),
        "exevo ulus tera" | "exevo ulus frigo" => {
            Area { form: Form::Round { reach: 4, sum: 5, hole: 1 }, ..around(4, 5) }
        }
        "exori med pug" => around(4, 8),
        "exori gran mas nia" => around(3, 6),
        "exevo fur tera" | "exevo fur frigo" => round(Center::Target, FAR, 4, 8),
        "exevo mort ora" => round(Center::Target, FAR, 2, 4),
        "exori dir san" | "exori dir moe" => round(Center::Target, FAR, 2, 3),
        "exevo tempo mas san" => round(Center::Target, 4, 2, 3),
        "exori mas amp pug" => round(Center::Target, FAR, 3, 4),
        "exevo vis hur" | "exevo tera hur" => wave(0, &[0, 0, 1, 1, 1]),
        "exevo flam hur"
        | "exevo frigo hur"
        | "exevo dis flam hur"
        | "exevo infir flam hur"
        | "exevo infir frigo hur" => wave(0, &[0, 1, 1, 2]),
        "exevo gran flam hur" => wave(0, &[0, 1, 1, 2, 2]),
        "exevo gran frigo hur" => wave(0, &[0, 1, 1]),
        "exevo vis lux" => wave(0, &[0; 5]),
        "exevo gran vis lux" | "exevo max mort" => wave(0, &[0; 8]),
        "exori min" | "exori infir min" => wave(0, &[1]),
        "exori mas pug" => wave(1, &[1, 1, 0]),
        "exori gran mas pug" => wave(1, &[2, 1, 1, 0]),
        "exori mas nia" => wave(2, &[2, 1]),
        "exori ico" | "exori gran ico" | "exori ico scu" | "utori kor" | "exori pug" | "exori infir pug"
        | "exori gran pug" | "exori nia" | "exori infir nia" | "exori gran nia" => one(1),
        "exori san" => one(4),
        "exori hur" | "exori amp kor" => one(5),
        words if words.starts_with("exori gran ") || words.starts_with("exori max ") => one(FAR),
        "exori con" | "exori infir con" | "exori amp vis" | "exori amp pug" | "exori infir amp pug" => one(FAR),
        _ => one(3),
    }
}

/// How many steps from one to the other.
pub fn distance(from: Position, to: Position) -> i32 {
    let (x, y) = between(from, to);
    x.abs().max(y.abs())
}

fn between(from: Position, to: Position) -> (i32, i32) {
    let far = |from: u16, to: u16| i32::from(to) - i32::from(from);
    (far(from.x, to.x), far(from.y, to.y))
}

/// Where the server turns who casts at someone. ASSUMED(15.40): to the north or the south when both sides are as far.
fn toward(from: Position, to: Position) -> Direction {
    match between(from, to) {
        (x, y) if x.abs() > y.abs() => {
            if x > 0 {
                Direction::East
            } else {
                Direction::West
            }
        }
        (_, y) if y > 0 => Direction::South,
        _ => Direction::North,
    }
}

/// Whose square is hit, with who casts at `own` and looks to `direction`.
pub struct Hit {
    form: Form,
    center: Position,
    direction: Direction,
}

impl Area {
    pub fn hits_one(&self) -> bool {
        self.form == Form::One
    }

    /// Nothing when it needs a target and there is none.
    pub fn placed(&self, own: Position, looks: Direction, target: Option<Position>, turns: bool) -> Option<Hit> {
        let center = if self.center == Center::Target { target? } else { own };
        let direction = target.filter(|_| turns).map_or(looks, |target| toward(own, target));
        Some(Hit { form: self.form, center, direction })
    }
}

impl Hit {
    pub fn is_on(&self, at: Position) -> bool {
        if at.z != self.center.z {
            return false;
        }
        let (x, y) = between(self.center, at);
        match self.form {
            Form::One => (x, y) == (0, 0),
            Form::Round { reach, sum, hole } => {
                let far = x.abs().max(y.abs());
                far > hole && far <= reach && x.abs() + y.abs() <= sum
            }
            Form::Wave { beside, ahead } => {
                let (side, front) = match self.direction {
                    Direction::North => (x, -y),
                    Direction::South => (x, y),
                    Direction::East => (y, x),
                    Direction::West => (y, -x),
                };
                let width = usize::try_from(front - 1).ok().and_then(|front| ahead.get(front));
                let is_beside = front == 0 && side != 0 && side.abs() <= beside;
                is_beside || width.is_some_and(|width| side.abs() <= *width)
            }
        }
    }
}
