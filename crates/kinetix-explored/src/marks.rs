// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player wrote on the map, in the file of the official client.

use std::fs;
use std::path::{Path, PathBuf};

use kinetix_assets::wire::{Field, Fields};
use kinetix_core::{FLOORS, Position};

use crate::Explored;

/// Pictures that a mark can have.
pub const ICONS: u8 = 40;
/// Letters of its text.
pub const LONGEST_TEXT: usize = 100;
const MOST_MARKS: usize = 10_000;
const FILE: &str = "minimapmarkers.bin";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub at: Position,
    pub icon: u8,
    pub text: String,
}

/// At most one for each tile.
#[derive(Debug, Default)]
pub struct Marks {
    list: Vec<Mark>,
    folder: Option<PathBuf>,
}

impl Marks {
    pub fn open(folder: Option<PathBuf>) -> Self {
        let list = folder.as_deref().map(|folder| folder.join(FILE)).map_or_else(Vec::new, |path| open(&path));
        Self { list, folder }
    }

    pub fn at(&self, at: Position) -> Option<&Mark> {
        self.list.iter().find(|mark| mark.at == at)
    }

    /// The ones on a floor between two corners.
    pub fn between(&self, first: (i32, i32), last: (i32, i32), floor: u8) -> impl Iterator<Item = &Mark> {
        self.list.iter().filter(move |mark| {
            let (x, y) = (i32::from(mark.at.x), i32::from(mark.at.y));
            mark.at.z == floor && (first.0..=last.0).contains(&x) && (first.1..=last.1).contains(&y)
        })
    }

    /// Takes the place of the one that was on the tile.
    pub fn put(&mut self, mark: Mark, explored: &Explored) {
        self.list.retain(|other| other.at != mark.at);
        if self.list.len() < MOST_MARKS {
            self.list.push(checked(mark));
        }
        self.keep(explored);
    }

    pub fn remove(&mut self, at: Position, explored: &Explored) {
        self.list.retain(|mark| mark.at != at);
        self.keep(explored);
    }

    fn keep(&self, explored: &Explored) {
        if let Some(folder) = &self.folder {
            explored.put(folder.join(FILE), write(&self.list));
        }
    }
}

fn checked(mut mark: Mark) -> Mark {
    mark.icon = mark.icon.min(ICONS - 1);
    if let Some((end, _)) = mark.text.char_indices().nth(LONGEST_TEXT) {
        mark.text.truncate(end);
    }
    mark
}

/// What the player wrote is never thrown away: a file that cannot be understood is put aside.
fn open(path: &Path) -> Vec<Mark> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            return Vec::new();
        }
    };
    read(&bytes).unwrap_or_else(|reason| {
        eprintln!("{}: {reason}", path.display());
        if let Err(error) = fs::rename(path, path.with_extension("unread")) {
            eprintln!("it could not be put aside: {error}");
        }
        Vec::new()
    })
}

fn read(bytes: &[u8]) -> Result<Vec<Mark>, &'static str> {
    let mut marks: Vec<Mark> = Vec::new();
    let mut fields = Fields::new(bytes);
    while let Some((number, field)) = fields.next_field()? {
        if number == 1 && marks.len() < MOST_MARKS {
            marks.push(read_mark(field.message()?)?);
        }
    }
    Ok(marks)
}

fn read_mark(mut fields: Fields<'_>) -> Result<Mark, &'static str> {
    let mut mark = Mark { at: Position::default(), icon: 0, text: String::new() };
    while let Some((number, field)) = fields.next_field()? {
        match (number, field) {
            (1, _) => {
                let mut place = field.message()?;
                while let Some((number, field)) = place.next_field()? {
                    match number {
                        1 => mark.at.x = field.small()?,
                        2 => mark.at.y = field.small()?,
                        3 => {
                            mark.at.z = Some(field.small()?).filter(|z| *z < FLOORS).ok_or("there is no such floor")?
                        }
                        _ => {}
                    }
                }
            }
            (2, _) => mark.icon = field.small()?,
            (3, Field::Bytes(text)) => mark.text = String::from_utf8_lossy(text).into_owned(),
            _ => {}
        }
    }
    Ok(checked(mark))
}

fn write(marks: &[Mark]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for mark in marks {
        let (mut place, mut one) = (Vec::new(), Vec::new());
        for (number, value) in (1..).zip([u64::from(mark.at.x), u64::from(mark.at.y), u64::from(mark.at.z)]) {
            put_number(&mut place, number, value);
        }
        put_bytes(&mut one, 1, &place);
        put_number(&mut one, 2, mark.icon.into());
        put_bytes(&mut one, 3, mark.text.as_bytes());
        // Always there in the official file, and always this.
        put_number(&mut one, 4, 0);
        put_bytes(&mut bytes, 1, &one);
    }
    bytes
}

fn put_varint(bytes: &mut Vec<u8>, mut number: u64) {
    while number >= 0x80 {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
}

fn put_number(bytes: &mut Vec<u8>, field: u8, number: u64) {
    bytes.push(field << 3);
    put_varint(bytes, number);
}

fn put_bytes(bytes: &mut Vec<u8>, field: u8, inside: &[u8]) {
    bytes.push(field << 3 | 2);
    put_varint(bytes, inside.len() as u64);
    bytes.extend(inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(x: u16, icon: u8, text: &str) -> Mark {
        Mark { at: Position { x, y: 32000, z: 7 }, icon, text: text.into() }
    }

    #[test]
    fn marks_are_written_as_the_official_client_does() {
        // One mark of a file made by it.
        let official = [&[0x0A, 0x12, 0x0A, 0x0A, 0x08][..], &[0xD1, 0xFE, 1, 0x10, 0x9C, 0xF9, 1, 0x18, 7]].concat();
        let official = [&official[..], &[0x10, 0, 0x1A, 0, 0x20, 0]].concat();
        let read_marks = read(&official).unwrap();
        assert_eq!(read_marks, [Mark { at: Position { x: 32593, y: 31900, z: 7 }, icon: 0, text: String::new() }]);
        assert_eq!(write(&read_marks), official);
        let marks = [mark(1, 39, "Depósito"), mark(40000, 3, "")];
        assert_eq!(read(&write(&marks)).unwrap(), marks);
        for at in 0..official.len() {
            let _ = read(&official[..at]);
            for byte in 0..=255 {
                let mut bad = official.clone();
                bad[at] = byte;
                let _ = read(&bad);
            }
        }
    }

    #[test]
    fn a_tile_has_one_mark_and_the_file_keeps_it() {
        let folder = std::env::temp_dir().join(format!("kinetix-marks-{}", std::process::id()));
        let explored = Explored::open(Some(folder.clone()), || {});
        let mut marks = Marks::open(Some(folder.clone()));
        marks.put(mark(5, 1, "first"), &explored);
        marks.put(mark(5, 200, &"é".repeat(300)), &explored);
        marks.put(mark(90, 2, "far"), &explored);
        assert_eq!(marks.between((0, 31990), (50, 32010), 7).count(), 1);
        assert_eq!(marks.between((0, 31990), (50, 32010), 6).count(), 0);
        marks.remove(mark(90, 0, "").at, &explored);
        drop(explored);
        let marks = Marks::open(Some(folder.clone()));
        assert_eq!(marks.list, [mark(5, 39, &"é".repeat(LONGEST_TEXT))]);

        fs::write(folder.join(FILE), [0x0A, 0xFF]).unwrap();
        assert!(Marks::open(Some(folder.clone())).list.is_empty());
        assert!(folder.join("minimapmarkers.unread").is_file() && !folder.join(FILE).exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
