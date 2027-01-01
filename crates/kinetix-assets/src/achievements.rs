// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The achievements that are no secret. The server names them only by a number, and tells all about the secret ones.

use crate::wire::Fields;
use crate::{AssetError, Catalog, sheet};

/// Much more than there are. A file with more than this is not the one of the game.
const MOST: usize = 10_000;

/// Where they are in the file.
const ACHIEVEMENT: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Achievement {
    pub number: u16,
    pub name: Box<str>,
    pub about: Box<str>,
    /// From 1 to 4.
    pub grade: u8,
}

/// The achievements by their numbers.
#[derive(Debug, Default)]
pub struct Achievements(Vec<Achievement>);

impl Achievements {
    /// Without the file there is none, and nothing else changes.
    pub fn open(catalog: &Catalog) -> Result<Self, AssetError> {
        let Some(path) = catalog.races() else { return Ok(Self::default()) };
        let mut file = Vec::new();
        let read = sheet::read_file(&path, &mut file).map_err(|error| error.to_string());
        let all = read.and_then(|()| Self::read(&file).map_err(str::to_owned));
        all.map_err(|reason| AssetError::File { path, reason })
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let (mut fields, mut all) = (Fields::new(bytes), Vec::new());
        while let Some((name, field)) = fields.next_field()? {
            if name != ACHIEVEMENT {
                continue;
            }
            if all.len() >= MOST {
                return Err("it has too many achievements");
            }
            all.push(achievement(field.message()?)?);
        }
        all.sort_by_key(|one: &Achievement| one.number);
        all.dedup_by_key(|one| one.number);
        all.shrink_to_fit();
        Ok(Self(all))
    }

    pub fn find(&self, number: u16) -> Option<&Achievement> {
        let place = self.0.binary_search_by_key(&number, |one| one.number).ok()?;
        self.0.get(place)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Achievement> {
        self.0.iter()
    }
}

fn achievement(mut fields: Fields<'_>) -> Result<Achievement, &'static str> {
    let mut one = Achievement::default();
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => one.number = field.small()?,
            2 => one.name = field.text()?.into(),
            3 => one.about = field.text()?.into(),
            4 => one.grade = field.small()?,
            _ => {}
        }
    }
    Ok(one)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: u8, inside: &[u8]) -> Vec<u8> {
        [&[name << 3 | 2, inside.len() as u8], inside].concat()
    }

    fn one(number: u8, name: &str, grade: u8) -> Vec<u8> {
        let (name, about) = (group(2, name.as_bytes()), group(3, b"You did it."));
        group(3, &[&[8, number][..], &name, &about, &[32, grade]].concat())
    }

    #[test]
    fn an_achievement_is_found_by_its_number() {
        let creature = group(1, &group(2, b"rat"));
        let all = Achievements::read(&[one(9, "Second", 3), creature, one(2, "First", 1)].concat()).unwrap();
        let names: Vec<_> = all.iter().map(|one| &*one.name).collect();
        assert_eq!(names, ["First", "Second"]);
        let second = all.find(9).unwrap();
        assert_eq!((&*second.about, second.grade), ("You did it.", 3));
        assert_eq!(all.find(3), None);
    }

    #[test]
    fn a_broken_file_is_refused() {
        assert!(Achievements::read(&[26, 50, 1]).is_err());
        assert!(Achievements::read(&one(1, "First", 0x80)).is_err(), "a number that does not end");
    }
}
