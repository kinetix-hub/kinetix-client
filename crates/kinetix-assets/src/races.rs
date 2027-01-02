// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The creatures that the server names only by a number: how each one is called and how it looks.

use crate::wire::Fields;
use crate::{AssetError, Catalog, sheet};

/// Much more than there are. A file with more than this is not the one of the game.
const MOST_RACES: usize = 20_000;

/// Where they are in the file.
const CREATURE: u32 = 1;
const BOSS: u32 = 5;

/// A kind of creature.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Race {
    pub number: u16,
    /// Every word begins with a large letter.
    pub name: Box<str>,
    /// 0 when it looks like a thing.
    pub outfit: u16,
    /// Head, body, legs and feet.
    pub colors: [u8; 4],
    pub addons: u8,
    pub item: u16,
    /// From 0, harmless, to 5, challenging.
    pub difficulty: u8,
    /// From 0, common, to 3, very rare.
    pub rarity: u8,
    /// It may come in the tasks of the task board.
    pub is_hunted: bool,
    /// Bosses are not in the bestiary.
    pub is_boss: bool,
    /// A boss that nobody looks for company against, as it is part of another one.
    pub is_apart: bool,
}

/// The creatures of the bestiary and the bosses, by their numbers.
#[derive(Debug, Default)]
pub struct Races(Vec<Race>);

impl Races {
    /// Without the file there is none, and nothing else changes.
    pub fn open(catalog: &Catalog) -> Result<Self, AssetError> {
        let Some(path) = catalog.races() else { return Ok(Self::default()) };
        let mut file = Vec::new();
        let read = sheet::read_file(&path, &mut file).map_err(|error| error.to_string());
        let races = read.and_then(|()| Self::read(&file).map_err(str::to_owned));
        races.map_err(|reason| AssetError::File { path, reason })
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let (mut fields, mut races) = (Fields::new(bytes), Vec::new());
        while let Some((name, field)) = fields.next_field()? {
            if !matches!(name, CREATURE | BOSS) {
                continue;
            }
            if races.len() >= MOST_RACES {
                return Err("it has too many creatures");
            }
            races.push(race(field.message()?, name == BOSS)?);
        }
        races.sort_by_key(|race: &Race| race.number);
        races.dedup_by_key(|race| race.number);
        races.shrink_to_fit();
        Ok(Self(races))
    }

    pub fn find(&self, number: u16) -> Option<&Race> {
        let place = self.0.binary_search_by_key(&number, |race| race.number).ok()?;
        self.0.get(place)
    }

    pub fn all(&self) -> impl Iterator<Item = &Race> {
        self.0.iter()
    }

    /// The numbers of the creatures of the bestiary with this in their names, which comes in small letters.
    pub fn named(&self, part: &str) -> Vec<u16> {
        self.0
            .iter()
            .filter(|race| !race.is_boss && race.name.to_lowercase().contains(part))
            .map(|race| race.number)
            .collect()
    }
}

fn race(mut fields: Fields<'_>, is_boss: bool) -> Result<Race, &'static str> {
    let mut race = Race { is_boss, ..Race::default() };
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => race.number = field.small()?,
            2 => {
                let name = field.text()?;
                // The bosses already have their large letters.
                let is_written = is_boss && name.contains(char::is_uppercase);
                race.name = if is_written { name.into() } else { capitalized(name).into() };
            }
            3 => look(&mut race, field.message()?)?,
            4 if is_boss => race.is_apart = field.is_true(),
            4 => race.difficulty = field.small()?,
            5 => race.rarity = field.small()?,
            7 => race.is_hunted = field.small::<u8>()? != 0,
            _ => {}
        }
    }
    Ok(race)
}

fn look(race: &mut Race, mut fields: Fields<'_>) -> Result<(), &'static str> {
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => race.outfit = field.small()?,
            2 => {
                let mut colors = field.message()?;
                while let Some((part, color)) = colors.next_field()? {
                    let place = (part as usize).checked_sub(1).and_then(|part| race.colors.get_mut(part));
                    if let Some(place) = place {
                        *place = color.small()?;
                    }
                }
            }
            3 => race.addons = field.small()?,
            4 => race.item = field.small()?,
            _ => {}
        }
    }
    Ok(())
}

/// The file has the names of the creatures in small letters.
fn capitalized(name: &str) -> String {
    let mut is_inside = false;
    let letter = |letter: char| {
        let begins = !is_inside && letter.is_alphabetic();
        is_inside = letter.is_alphanumeric() || letter == '\'';
        if begins { letter.to_uppercase().collect() } else { letter.to_string() }
    };
    name.chars().map(letter).collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: u8, inside: &[u8]) -> Vec<u8> {
        [&[name << 3 | 2, inside.len() as u8], inside].concat()
    }

    fn race(number: u8, name: &str, look: &[u8]) -> Vec<u8> {
        group(1, &[&[8, number][..], &group(2, name.as_bytes()), &group(3, look), &[32, 3, 40, 2, 56, 1]].concat())
    }

    #[test]
    fn a_creature_is_found_by_its_number_and_by_its_name() {
        let colors = group(2, &[8, 1, 16, 2, 24, 3, 32, 4]);
        let second = race(21, "rat", &[&[8, 21][..], &colors, &[24, 3]].concat());
        let other = group(2, b"ignored");
        let boss = group(5, &[&[8, 46][..], &group(2, b"Ron the Rat"), &group(3, &[8, 9])].concat());
        let races =
            Races::read(&[second, other, boss, race(5, "mooh'tah two-headed rat", &[32, 99])].concat()).unwrap();
        let rat = races.find(21).unwrap();
        assert_eq!((&*rat.name, rat.outfit, rat.colors, rat.addons), ("Rat", 21, [1, 2, 3, 4], 3));
        assert_eq!((rat.difficulty, rat.rarity, rat.is_hunted), (3, 2, true));
        let thing = races.find(5).unwrap();
        assert_eq!((&*thing.name, thing.outfit, thing.item), ("Mooh'tah Two-Headed Rat", 0, 99));
        let boss = races.find(46).unwrap();
        assert_eq!((&*boss.name, boss.outfit, boss.is_boss), ("Ron the Rat", 9, true));
        assert_eq!((races.named("rat"), races.named("two-h"), races.find(6)), (vec![5, 21], vec![5], None));
    }

    #[test]
    fn a_broken_file_is_refused() {
        assert!(Races::read(&[10, 50, 1]).is_err());
        assert!(Races::read(&race(1, "rat", &[8, 0xFF, 0xFF, 0xFF, 0x7F])).is_err(), "a look too large");
    }
}
