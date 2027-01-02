// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The names of the quests that players look for company for.

use crate::wire::Fields;
use crate::{AssetError, Catalog, sheet};

/// Much more than there are. A file with more than this is not the one of the game.
const MOST: usize = 10_000;

/// Where they are in the file.
const QUEST: u32 = 6;

/// The quests by their numbers.
#[derive(Debug, Default)]
pub struct QuestNames(Vec<(u16, Box<str>)>);

impl QuestNames {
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
            if name != QUEST {
                continue;
            }
            if all.len() >= MOST {
                return Err("it has too many quests");
            }
            all.push(quest(field.message()?)?);
        }
        all.sort_by_key(|(number, _)| *number);
        all.dedup_by_key(|(number, _)| *number);
        Ok(Self(all))
    }

    pub fn find(&self, number: u16) -> Option<&str> {
        let place = self.0.binary_search_by_key(&number, |(number, _)| *number).ok()?;
        self.0.get(place).map(|(_, name)| &**name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u16, &str)> {
        self.0.iter().map(|(number, name)| (*number, &**name))
    }
}

fn quest(mut fields: Fields<'_>) -> Result<(u16, Box<str>), &'static str> {
    let mut quest = (0, Box::default());
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => quest.0 = field.small()?,
            2 => quest.1 = field.text()?.into(),
            _ => {}
        }
    }
    Ok(quest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quests_are_known_by_their_numbers() {
        let file = [&[50, 7, 8, 9, 18, 3][..], b"Two", &[50, 7, 8, 3, 18, 3], b"One", &[10, 2, 8, 1]].concat();
        let quests = QuestNames::read(&file).unwrap();
        assert_eq!(quests.iter().collect::<Vec<_>>(), [(3, "One"), (9, "Two")]);
        assert_eq!((quests.find(9), quests.find(4)), (Some("Two"), None));
        assert!(QuestNames::read(&[50, 90, 1]).is_err(), "it ends too soon");
    }
}
