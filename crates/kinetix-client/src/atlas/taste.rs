// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How this character likes to see the map, which is kept for the next time.

use kinetix_assets::Ground;
use kinetix_core::{FLOORS, Position};
use kinetix_explored::ICONS;
use toml::{Table, Value};

/// What is seen at the side of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Area(u16),
    Subarea(u16),
    Passage(Position),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Taste {
    /// Which marks are seen, one bit for each picture.
    icons: u64,
    pub people: bool,
    pub passages: bool,
    pub houses: bool,
    pub ground: Ground,
    /// From 0 to 100.
    pub separator: f64,
    /// Whether each frame at the side is open.
    pub open: [bool; 3],
    pub picked: Option<Picked>,
}

impl Default for Taste {
    fn default() -> Self {
        Self {
            icons: 0,
            people: false,
            passages: false,
            houses: false,
            ground: Ground::Seen,
            separator: 0.0,
            open: [true; 3],
            picked: None,
        }
    }
}

const ALL: u64 = (1 << ICONS) - 1;

impl Taste {
    pub fn shows(&self, icon: u8) -> bool {
        self.icons >> icon.min(63) & 1 == 1
    }

    pub fn flip(&mut self, icon: u8) {
        if icon < ICONS {
            self.icons ^= 1 << icon;
        }
    }

    pub fn shows_all(&self) -> bool {
        self.icons == ALL && self.people && self.passages && self.houses
    }

    pub fn show_all(&mut self, is_on: bool) {
        self.icons = if is_on { ALL } else { 0 };
        (self.people, self.passages, self.houses) = (is_on, is_on, is_on);
    }

    pub fn read(kept: Option<&Value>) -> Self {
        let (mut taste, Some(kept)) = (Self::default(), kept.and_then(Value::as_table)) else {
            return Self::default();
        };
        let is_on = |name: &str| kept.get(name).and_then(Value::as_bool);
        let small = |value: &Value| value.as_integer().and_then(|number| u16::try_from(number).ok());
        for icon in kept.get("marks").and_then(Value::as_array).into_iter().flatten().filter_map(small) {
            if icon < u16::from(ICONS) {
                taste.icons |= 1 << icon;
            }
        }
        taste.people = is_on("people").unwrap_or(false);
        taste.passages = is_on("passages").unwrap_or(false);
        taste.houses = is_on("houses").unwrap_or(false);
        if is_on("drawn").unwrap_or(false) {
            taste.ground = Ground::Drawn;
        }
        let separator = kept.get("separator").and_then(Value::as_integer).unwrap_or(0);
        taste.separator = separator.clamp(0, 100) as f64;
        let folded = kept.get("folded").and_then(Value::as_array);
        for place in folded.into_iter().flatten().filter_map(small) {
            if let Some(open) = taste.open.get_mut(usize::from(place)) {
                *open = false;
            }
        }
        let number = |name: &str| kept.get(name).and_then(small);
        let passage = || {
            let at = kept.get("passage")?.as_array()?;
            let part = |place: usize| at.get(place).and_then(small);
            let z = u8::try_from(part(2)?).ok().filter(|floor| *floor < FLOORS)?;
            Some(Position { x: part(0)?, y: part(1)?, z })
        };
        let region = number("area").map(Picked::Area).or_else(|| number("subarea").map(Picked::Subarea));
        taste.picked = region.or_else(|| passage().map(Picked::Passage));
        taste
    }

    pub fn kept(&self) -> Value {
        let mut kept = Table::new();
        let number = |number: u16| Value::Integer(number.into());
        let icons = (0..ICONS).filter(|icon| self.shows(*icon)).map(|icon| number(icon.into())).collect();
        kept.insert("marks".into(), Value::Array(icons));
        let drawn = self.ground == Ground::Drawn;
        let words = [("people", self.people), ("passages", self.passages), ("houses", self.houses), ("drawn", drawn)];
        kept.extend(words.map(|(name, is_on)| (name.to_owned(), Value::Boolean(is_on))));
        kept.insert("separator".into(), Value::Integer(self.separator.round() as i64));
        let folded = self.open.iter().enumerate().filter(|(_, open)| !**open);
        kept.insert("folded".into(), Value::Array(folded.map(|(place, _)| number(place as u16)).collect()));
        let picked = self.picked.map(|picked| match picked {
            Picked::Area(area) => ("area", number(area)),
            Picked::Subarea(subarea) => ("subarea", number(subarea)),
            Picked::Passage(Position { x, y, z }) => {
                ("passage", Value::Array(vec![number(x), number(y), number(z.into())]))
            }
        });
        kept.extend(picked.map(|(name, value)| (name.to_owned(), value)));
        Value::Table(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_chosen_is_there_the_next_time() {
        let mut taste = Taste { people: true, ground: Ground::Drawn, separator: 40.0, ..Taste::default() };
        taste.flip(0);
        taste.flip(ICONS - 1);
        taste.flip(200);
        taste.open[1] = false;
        let at = Position { x: 32000, y: 32100, z: 9 };
        for picked in [None, Some(Picked::Area(3)), Some(Picked::Subarea(40)), Some(Picked::Passage(at))] {
            taste.picked = picked;
            assert_eq!(Taste::read(Some(&taste.kept())), taste);
        }
    }

    #[test]
    fn a_broken_file_is_as_if_there_was_none() {
        assert_eq!(Taste::read(Some(&Value::Integer(3))), Taste::default());
        let wrong = "marks = [99, -1, 'a']\nfolded = [7]\npassage = [1, 2, 30]\nseparator = 900";
        let taste = Taste::read(Some(&Value::Table(wrong.parse().unwrap())));
        assert_eq!(taste, Taste { separator: 100.0, ..Taste::default() });
    }

    #[test]
    fn all_of_them_at_once() {
        let mut taste = Taste::default();
        taste.show_all(true);
        assert!(taste.shows_all() && taste.shows(ICONS - 1));
        taste.flip(4);
        assert!(!taste.shows_all() && !taste.shows(4));
    }
}
