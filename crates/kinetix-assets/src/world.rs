// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The map of the whole world: its regions, who lives in them and the pictures that it is made of.

use std::path::{Path, PathBuf};

use kinetix_core::{FLOORS, Position};

use crate::wire::{Field, Fields};
use crate::{AssetError, Catalog, catalog, sheet};

type Result<T> = std::result::Result<T, &'static str>;

/// Much more than the world has. What is beyond is an error.
const MOST: usize = 20_000;
/// Pixels to a side of a picture.
const MOST_SIDE: u32 = 2048;
/// Where a picture says how large it is, and where its pixels begin.
const SIZE: usize = 18;
const START: usize = 10;
const TILE: f32 = 32.0;

/// A part of the world with a name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Region {
    pub number: u16,
    pub name: Box<str>,
    /// It has others, which are its subareas.
    pub is_area: bool,
    pub subareas: Vec<u16>,
    /// Where its name is on the map, for the ones that are seen from above.
    pub label: Option<Position>,
    /// It is not for everybody, and is not explored.
    pub is_apart: bool,
    /// The names that players give to it. Empty for most.
    pub alias: Box<str>,
}

/// Someone to talk with, who is always around the same place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: Box<str>,
    pub at: Position,
    pub subarea: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// As the game is.
    Seen,
    /// With the colors of the small map.
    Drawn,
}

/// A picture of a piece of a floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub ground: Ground,
    pub at: Position,
    /// In pixels.
    pub size: (u32, u32),
    /// Pixels for each tile.
    pub density: f32,
    file: Box<str>,
}

/// Which tiles of the floor of the surface are of a subarea. Each pixel of the picture is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub subarea: u16,
    pub at: Position,
    pub size: (u32, u32),
    file: Box<str>,
}

/// Colors with their opacity, from the top left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

#[derive(Debug, Default)]
pub struct WorldMap {
    folder: PathBuf,
    /// By their numbers.
    regions: Vec<Region>,
    pub people: Vec<Person>,
    pub pieces: Vec<Piece>,
    pub masks: Vec<Mask>,
    /// The first and the last tile.
    pub first: Position,
    pub last: Position,
}

impl WorldMap {
    /// Without the file there is nothing in it, and nothing else changes.
    pub fn open(catalog: &Catalog) -> std::result::Result<Self, AssetError> {
        let Some(path) = catalog.world() else { return Ok(Self::default()) };
        let mut file = Vec::new();
        let read = sheet::read_file(&path, &mut file).map_err(|error| error.to_string());
        let world = read.and_then(|()| Self::read(&file).map_err(str::to_owned));
        let mut world = world.map_err(|reason| AssetError::File { path: path.clone(), reason })?;
        world.folder = path.parent().unwrap_or(Path::new("")).to_owned();
        Ok(world)
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let (mut fields, mut world) = (Fields::new(bytes), Self::default());
        while let Some((name, field)) = fields.next_field()? {
            if world.regions.len().max(world.people.len()).max(world.pieces.len()).max(world.masks.len()) >= MOST {
                return Err("it has too many parts");
            }
            match name {
                1 => world.regions.push(region(field.message()?)?),
                2 => world.people.push(person(field.message()?)?),
                3 => match picture(field.message()?)? {
                    Kind::Mask(mask) => world.masks.push(mask),
                    Kind::Piece(piece) => world.pieces.push(piece),
                },
                4 => world.first = position(field)?,
                5 => world.last = position(field)?,
                _ => {}
            }
        }
        world.regions.sort_by_key(|region| region.number);
        world.regions.dedup_by_key(|region| region.number);
        Ok(world)
    }

    pub fn region(&self, number: u16) -> Option<&Region> {
        let place = self.regions.binary_search_by_key(&number, |region| region.number).ok()?;
        self.regions.get(place)
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    pub fn piece_path(&self, piece: &Piece) -> PathBuf {
        self.folder.join(&*piece.file)
    }

    pub fn mask_path(&self, mask: &Mask) -> PathBuf {
        self.folder.join(&*mask.file)
    }
}

impl Picture {
    /// Opens a picture that must have this size.
    pub fn open(path: &Path, size: (u32, u32)) -> std::result::Result<Self, AssetError> {
        let mut file = Vec::new();
        let read = sheet::read_file(path, &mut file).map_err(|error| error.to_string());
        let picture = read.and_then(|()| Self::read(&file, size));
        picture.map_err(|reason| AssetError::File { path: path.to_owned(), reason })
    }

    fn read(file: &[u8], (width, height): (u32, u32)) -> std::result::Result<Self, String> {
        let length = width as usize * 4;
        let bytes = sheet::unpack(file, length * height as usize + 4096)?;
        let number = |at: usize| bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).map(u32::from_le_bytes);
        if (number(SIZE), number(SIZE + 4)) != (Some(width), Some(height)) {
            return Err("the picture has another size".into());
        }
        let lines = number(START).and_then(|start| bytes.get(start as usize..)?.get(..length * height as usize));
        let lines = lines.ok_or("the picture ends too soon")?;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        // The last line comes first.
        for line in lines.chunks_exact(length.max(1)).rev() {
            pixels.extend(line.as_chunks::<4>().0.iter().map(|&[blue, green, red, alpha]| [red, green, blue, alpha]));
        }
        Ok(Self { width, height, pixels })
    }
}

fn region(mut fields: Fields<'_>) -> Result<Region> {
    let mut region = Region::default();
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => region.number = field.small()?,
            2 => region.name = field.text()?.into(),
            3 => region.is_area = field.number()? == 1,
            4 => {
                let mut numbers = Vec::new();
                field.numbers(&mut numbers)?;
                region.subareas.extend(numbers.into_iter().filter_map(|number| u16::try_from(number).ok()));
            }
            5 => region.label = Some(position(field)?),
            6 => region.is_apart = field.is_true(),
            7 => region.alias = field.text()?.into(),
            _ => {}
        }
    }
    Ok(region)
}

fn person(mut fields: Fields<'_>) -> Result<Person> {
    let mut person = Person { name: "".into(), at: Position::default(), subarea: 0 };
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => person.name = field.text()?.into(),
            2 => person.at = position(field)?,
            3 => person.subarea = field.small()?,
            _ => {}
        }
    }
    Ok(person)
}

enum Kind {
    Mask(Mask),
    Piece(Piece),
}

fn picture(mut fields: Fields<'_>) -> Result<Kind> {
    let (mut kind, mut at, mut file, mut size) = (0, Position::default(), "", (0, 0));
    let (mut subarea, mut scale) = (0, 0.0);
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => kind = field.number()?,
            2 => at = position(field)?,
            3 => file = field.text()?,
            4 => size.0 = field.number()?,
            5 => size.1 = field.number()?,
            6 => subarea = field.small()?,
            7 => scale = field.float()?,
            _ => {}
        }
    }
    if !catalog::is_name(file) {
        return Err("a picture is outside of the folder");
    }
    let file = file.into();
    if kind == 0 {
        return if (1..=MOST_SIDE).contains(&size.0) && (1..=MOST_SIDE).contains(&size.1) {
            Ok(Kind::Mask(Mask { subarea, at, size, file }))
        } else {
            Err("a picture has a wrong size")
        };
    }
    // The size of the ones of the ground is told in tiles.
    let density = scale * TILE;
    let pixels = |tiles: u32| (tiles as f32 * density) as u32;
    let size = (pixels(size.0), pixels(size.1));
    if !(1..=MOST_SIDE).contains(&size.0) || !(1..=MOST_SIDE).contains(&size.1) {
        return Err("a picture has a wrong size");
    }
    let ground = if kind == 1 { Ground::Seen } else { Ground::Drawn };
    Ok(Kind::Piece(Piece { ground, at, size, density, file }))
}

fn position(field: Field<'_>) -> Result<Position> {
    let (mut fields, mut at) = (field.message()?, Position::default());
    while let Some((name, field)) = fields.next_field()? {
        match name {
            1 => at.x = field.small()?,
            2 => at.y = field.small()?,
            3 => at.z = field.small()?,
            _ => {}
        }
    }
    if at.z < FLOORS { Ok(at) } else { Err("a floor does not exist") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: u8, inside: &[u8]) -> Vec<u8> {
        [&[name << 3 | 2, inside.len() as u8], inside].concat()
    }

    fn place(name: u8, x: u8, y: u8, z: u8) -> Vec<u8> {
        group(name, &[8, x, 16, y, 24, z])
    }

    /// A picture file of three by two pixels, whose red counts them from the top left.
    fn file() -> Vec<u8> {
        let mut picture = vec![0; 54];
        (picture[START], picture[SIZE], picture[SIZE + 4]) = (54, 3, 2);
        for red in [3, 4, 5, 0, 1, 2] {
            picture.extend([0, 7, red, 255]);
        }
        let mut data = Vec::new();
        lzma_rs::lzma_compress(&mut picture.as_slice(), &mut data).unwrap();
        // Both sizes are short ones.
        [&[0; 29][..], &[0x70, 0x0a, 78, 60], &data].concat()
    }

    #[test]
    fn the_world_has_regions_people_and_pictures() {
        let area = group(1, &[&[8, 9][..], &group(2, b"North"), &[24, 1, 32, 3, 32, 4], &place(5, 7, 8, 7)].concat());
        let subarea = group(1, &[&[8, 3][..], &group(2, b"Hill"), &[24, 2, 48, 1], &group(7, b"Mount")].concat());
        let person = group(2, &[group(1, b"Ann"), place(2, 1, 2, 7), vec![24, 3]].concat());
        let scale = [&[7 << 3 | 1][..], &(1.0_f64 / 16.0).to_le_bytes()].concat();
        let piece = [&[8, 1][..], &place(2, 5, 6, 4), &group(3, b"seen"), &[32, 100, 40, 50], &scale].concat();
        let mask = [&place(2, 5, 6, 7)[..], &group(3, b"mask"), &[32, 3, 40, 2, 48, 3]].concat();
        let all = [area, subarea, person, group(3, &piece), group(3, &mask), place(4, 1, 1, 0), place(5, 90, 80, 7)];
        let world = WorldMap::read(&all.concat()).unwrap();
        let north = world.region(9).unwrap();
        assert_eq!((&*north.name, north.is_area, &north.subareas[..]), ("North", true, &[3, 4][..]));
        assert_eq!((north.label, north.is_apart), (Some(Position { x: 7, y: 8, z: 7 }), false));
        let hill = world.region(3).unwrap();
        assert_eq!((&*hill.name, hill.is_area, hill.label, hill.is_apart), ("Hill", false, None, true));
        assert_eq!((&*hill.alias, &*north.alias), ("Mount", ""));
        assert_eq!((&*world.people[0].name, world.people[0].subarea), ("Ann", 3));
        let piece = &world.pieces[0];
        assert_eq!((piece.ground, piece.size, piece.density, piece.at.z), (Ground::Seen, (200, 100), 2.0, 4));
        assert_eq!((world.masks[0].subarea, world.masks[0].size), (3, (3, 2)));
        assert_eq!((world.first.x, world.last.x, world.region(4)), (1, 90, None));
    }

    #[test]
    fn a_picture_is_read_from_the_top_and_only_with_its_size() {
        let picture = Picture::read(&file(), (3, 2)).unwrap();
        let reds: Vec<_> = picture.pixels.iter().map(|pixel| pixel[0]).collect();
        assert_eq!((reds, picture.pixels[0]), (vec![0, 1, 2, 3, 4, 5], [0, 7, 0, 255]));
        assert!(Picture::read(&file(), (2, 3)).is_err() && Picture::read(&file()[..50], (3, 2)).is_err());
    }

    #[test]
    fn a_broken_file_is_refused() {
        assert!(WorldMap::read(&[10, 50, 1]).is_err());
        let outside = [&[8, 1][..], &group(3, b"../secret"), &[32, 9, 40, 9]].concat();
        assert!(WorldMap::read(&group(3, &outside)).is_err(), "outside of the folder");
        assert!(WorldMap::read(&group(3, &[&group(3, b"none")[..], &[32, 0, 40, 9]].concat())).is_err(), "no width");
        assert!(WorldMap::read(&place(4, 1, 1, 16)).is_err(), "a floor that does not exist");
    }
}
