// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The houses of the world, which the server names only by a number, and what is built in each one.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::ops::Range;
use std::path::Path;

use kinetix_core::{FLOORS, Position};

use crate::wire::{Field, Fields};
use crate::{AssetError, Catalog, sheet};

/// Much more than there are. A file with more than this is not the one of the game.
const MOST: usize = 20_000;
/// Much larger than the largest one, in tiles of all of its floors.
const MOST_TILES: usize = 200_000;
/// Ten times the file of 15.40. Of a larger one the rest is not read, and then it is refused.
const MOST_BYTES: u64 = 16 << 20;
/// Where they are in the file.
const HOUSE: u32 = 4;

const WRONG_PLACE: &str = "a house is out of the world";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct House {
    pub number: u32,
    pub name: Box<str>,
    /// Something to know about it. Most have nothing.
    pub about: Box<str>,
    /// Gold for a month.
    pub rent: u32,
    pub beds: u32,
    pub at: Position,
    /// Square meters.
    pub size: u32,
    pub is_guildhall: bool,
    pub town: Box<str>,
    pub is_shop: bool,
}

/// The houses by their numbers.
#[derive(Debug, Default)]
pub struct Houses(Vec<House>);

impl Houses {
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
            if name != HOUSE {
                continue;
            }
            if all.len() >= MOST {
                return Err("it has too many houses");
            }
            all.push(house(field.message()?)?);
        }
        all.sort_by_key(|house: &House| house.number);
        all.dedup_by_key(|house| house.number);
        all.shrink_to_fit();
        Ok(Self(all))
    }

    pub fn find(&self, number: u32) -> Option<&House> {
        let place = self.0.binary_search_by_key(&number, |house| house.number).ok()?;
        self.0.get(place)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &House> {
        self.0.iter()
    }
}

fn house(mut fields: Fields<'_>) -> Result<House, &'static str> {
    let mut house = House::default();
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => house.number = field.number()?,
            2 => house.name = field.text()?.into(),
            3 => house.about = field.text()?.into(),
            4 => house.rent = field.number()?,
            5 => house.beds = field.number()?,
            6 => house.at = position(field)?,
            7 => house.size = field.number()?,
            8 => house.is_guildhall = field.is_true(),
            9 => house.town = field.text()?.into(),
            10 => house.is_shop = field.is_true(),
            _ => {}
        }
    }
    Ok(house)
}

fn position(field: Field<'_>) -> Result<Position, &'static str> {
    let (mut fields, mut at) = (field.message()?, Position::default());
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => at.x = field.small()?,
            2 => at.y = field.small()?,
            3 => at.z = field.small()?,
            _ => {}
        }
    }
    if at.z < FLOORS { Ok(at) } else { Err(WRONG_PLACE) }
}

/// Something that stands in a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Furniture {
    pub id: u16,
    /// How many there are, or what is in it.
    pub amount: u8,
}

/// What is built in a house and around it, floor by floor from the highest one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blueprint {
    /// The first tile of the highest floor.
    pub corner: Position,
    pub width: u16,
    pub height: u16,
    pub floors: u8,
    /// Column after column of each floor.
    tiles: Vec<Box<[Furniture]>>,
}

impl Blueprint {
    /// A place where nothing is known to be built.
    pub fn nothing(corner: Position) -> Self {
        Self { corner, ..Self::default() }
    }

    /// Everything on a tile, from below. `x` and `y` are counted from the corner.
    pub fn tile(&self, x: u16, y: u16, floor: u8) -> &[Furniture] {
        let Some(z) = floor.checked_sub(self.corner.z) else { return &[] };
        if x >= self.width || y >= self.height || z >= self.floors {
            return &[];
        }
        // Column after column of each floor.
        let (width, height) = (usize::from(self.width), usize::from(self.height));
        let place = (usize::from(z) * width + usize::from(x)) * height + usize::from(y);
        self.tiles.get(place).map_or(&[], |tile| tile)
    }

    /// The floor under everything else.
    pub fn lowest(&self) -> u8 {
        self.corner.z + self.floors.max(1) - 1
    }

    fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let (mut fields, mut plan, mut tiles) = (Fields::new(bytes), Self::default(), None);
        while let Some((name, field)) = fields.next_field()? {
            match name {
                1 => plan.corner = position(field)?,
                2 => {
                    let mut size = field.message()?;
                    while let Some((name, field)) = size.next_field()? {
                        match name {
                            1 => plan.width = field.small()?,
                            2 => plan.height = field.small()?,
                            3 => plan.floors = field.small()?,
                            _ => {}
                        }
                    }
                }
                3 => tiles = Some(field.message()?),
                _ => {}
            }
        }
        if u32::from(plan.corner.z) + u32::from(plan.floors) > FLOORS.into() {
            return Err(WRONG_PLACE);
        }
        let count = usize::from(plan.width) * usize::from(plan.height) * usize::from(plan.floors);
        if count > MOST_TILES {
            return Err("a house is too large");
        }
        plan.tiles.reserve_exact(count);
        while let Some((name, field)) = tiles.as_mut().map_or(Ok(None), Fields::next_field)? {
            if name == 2 {
                let mut all = field.message()?;
                while let Some((name, field)) = all.next_field()? {
                    if name == 3 {
                        plan.add(field.message()?, count)?;
                    }
                }
            }
        }
        if plan.tiles.len() == count { Ok(plan) } else { Err("a house does not have all of its tiles") }
    }

    /// A tile, and the ones with nothing that come after it.
    fn add(&mut self, mut fields: Fields<'_>, most: usize) -> Result<(), &'static str> {
        let (mut things, mut empty) = (Vec::new(), 0);
        while let Some((name, field)) = fields.next_field()? {
            match name {
                1 => things.push(furniture(field.message()?)?),
                2 => empty = field.number()? as usize,
                _ => {}
            }
        }
        if empty >= most - self.tiles.len().min(most) {
            return Err("a house has too many tiles");
        }
        self.tiles.push(things.into());
        self.tiles.extend(std::iter::repeat_n(Box::default(), empty));
        Ok(())
    }
}

fn furniture(mut fields: Fields<'_>) -> Result<Furniture, &'static str> {
    let mut thing = Furniture { id: 0, amount: 1 };
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => thing.id = field.small()?,
            // ASSUMED(15.40): one is how many there are and the other what is in it. Each only comes with things of its kind.
            101 | 102 => {
                let mut inside = field.message()?;
                while let Some((name, field)) = inside.next_field()? {
                    if name == 2 {
                        thing.amount = field.small()?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(thing)
}

/// What is built in every house. Each one is only read when it is seen.
#[derive(Debug, Default)]
pub struct Blueprints {
    file: Vec<u8>,
    places: HashMap<u32, Range<usize>>,
}

impl Blueprints {
    /// The file that the catalog tells.
    pub fn open(path: &Path) -> Result<Self, AssetError> {
        let mut file = Vec::new();
        let read = File::open(path).and_then(|opened| opened.take(MOST_BYTES).read_to_end(&mut file));
        let all = read.map_err(|error| error.to_string()).and_then(|_| Self::read(file).map_err(str::to_owned));
        all.map_err(|reason| AssetError::File { path: path.to_owned(), reason })
    }

    pub fn read(file: Vec<u8>) -> Result<Self, &'static str> {
        let (mut fields, mut places) = (Fields::new(&file), HashMap::new());
        while let Some((name, field)) = fields.next_field()? {
            if name != 1 {
                continue;
            }
            if places.len() >= MOST {
                return Err("it has too many houses");
            }
            let (mut house, mut number, mut plan) = (field.message()?, 0, None);
            while let Some((name, field)) = house.next_field()? {
                match name {
                    1 => number = field.number()?,
                    2 => plan = Some(field.bytes()?),
                    _ => {}
                }
            }
            // Where it is in the file.
            let start = |plan: &[u8]| plan.as_ptr().addr() - file.as_ptr().addr();
            if let Some(plan) = plan.filter(|plan| !plan.is_empty()) {
                places.insert(number, start(plan)..start(plan) + plan.len());
            }
        }
        Ok(Self { file, places })
    }

    /// `None` when it is not there.
    pub fn of(&self, house: u32) -> Option<Result<Blueprint, &'static str>> {
        self.file.get(self.places.get(&house)?.clone()).map(Blueprint::read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: u8, inside: &[u8]) -> Vec<u8> {
        [&[name << 3 | 2, inside.len() as u8], inside].concat()
    }

    #[test]
    fn a_house_is_found_by_its_number() {
        let house = |number: u8, name: &str| {
            let words = [group(2, name.as_bytes()), group(6, &[8, 9, 16, 8, 24, 7]), group(9, b"Carlin")].concat();
            group(4, &[&[8, number][..], &words, &[32, 100, 40, 2, 56, 30, 64, 1]].concat())
        };
        let houses = Houses::read(&[house(9, "Inn"), group(1, b"\x08\x01"), house(3, "Hut")].concat()).unwrap();
        assert_eq!(houses.iter().map(|house| &*house.name).collect::<Vec<_>>(), ["Hut", "Inn"]);
        let hut = houses.find(3).unwrap();
        assert_eq!((hut.rent, hut.beds, hut.size, hut.is_guildhall, hut.is_shop), (100, 2, 30, true, false));
        assert_eq!((hut.at, &*hut.town), (Position { x: 9, y: 8, z: 7 }, "Carlin"));
        assert_eq!(houses.find(4), None);
        assert!(Houses::read(&group(4, &group(6, &[24, 16]))).is_err(), "under the last floor");
    }

    /// Two to the side and three down, with two floors. A cup on the first tile, two tiles with nothing under it and
    /// another thing at the top of the second column.
    fn plan(empty: u8, floors: u8) -> Vec<u8> {
        let cup = [&[8, 50][..], &[0xB2, 0x06, 2, 16, 4]].concat();
        let tiles = [
            group(3, &[group(1, &[8, 40]), group(1, &cup), vec![16, empty]].concat()),
            group(3, &group(1, &[8, 41])),
            group(3, &[16, 7]),
        ];
        let size = group(2, &[8, 2, 16, 3, 24, floors]);
        let plan = [group(1, &[8, 90, 16, 91, 24, 6]), size, group(3, &group(2, &tiles.concat()))].concat();
        group(1, &[&[8, 7][..], &group(2, &plan)].concat())
    }

    #[test]
    fn what_is_built_is_known_tile_by_tile() {
        let all = Blueprints::read(plan(2, 2)).unwrap();
        assert!(all.of(8).is_none());
        let house = all.of(7).unwrap().unwrap();
        assert_eq!((house.corner, house.lowest()), (Position { x: 90, y: 91, z: 6 }, 7));
        assert_eq!(house.tile(0, 0, 6), [Furniture { id: 40, amount: 1 }, Furniture { id: 50, amount: 4 }]);
        assert_eq!(house.tile(1, 0, 6), [Furniture { id: 41, amount: 1 }]);
        for (x, y, floor) in [(1, 1, 6), (0, 1, 6), (0, 3, 6), (0, 0, 7), (0, 0, 5), (2, 0, 6), (0, 0, 8)] {
            assert!(house.tile(x, y, floor).is_empty());
        }
    }

    #[test]
    fn a_broken_house_is_refused() {
        assert!(Blueprints::read(plan(1, 2)).unwrap().of(7).unwrap().is_err(), "tiles are missing");
        assert!(Blueprints::read(plan(100, 2)).unwrap().of(7).unwrap().is_err(), "too many tiles");
        assert!(Blueprints::read(plan(2, 30)).unwrap().of(7).unwrap().is_err(), "under the last floor");
        assert!(Blueprints::read(vec![10, 90, 1]).is_err());
    }
}
