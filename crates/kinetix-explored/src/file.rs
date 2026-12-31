// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! One square of the map in two images, as the official client keeps them: a pixel for each tile.

use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use crate::{BLOCKED, UNKNOWN};

/// Tiles on each side of a square.
pub const SIDE: usize = 256;
pub const TILES: usize = SIDE * SIDE;
/// Colors that a tile can have. Zero is also a tile that was never seen.
pub const COLORS: u8 = 216;
/// No image of this size needs so much.
const MOST_BYTES: u64 = 1024 * 1024;

/// Column, line and floor of a square.
pub type Key = (u8, u8, u8);

/// A color and a cost for each tile, line by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheets {
    pub colors: Vec<u8>,
    pub costs: Vec<u8>,
}

impl Default for Sheets {
    fn default() -> Self {
        Self { colors: vec![0; TILES], costs: vec![UNKNOWN; TILES] }
    }
}

fn place(folder: &Path, kind: &str, (column, line, floor): Key) -> PathBuf {
    let start = |number: u8| usize::from(number) * SIDE;
    folder.join(format!("Minimap_{kind}_{}_{}_{floor}.png", start(column), start(line)))
}

/// `None` when nothing of it was seen. An image that cannot be understood is as if it was not there; what cannot be read
/// now may be read later, and is an error.
pub fn read(folder: &Path, key: Key) -> std::io::Result<Option<Sheets>> {
    let sheet = |kind: &str| -> std::io::Result<Option<Vec<u8>>> {
        let path = place(folder, kind, key);
        let mut bytes = Vec::new();
        match File::open(&path) {
            Ok(file) => file.take(MOST_BYTES).read_to_end(&mut bytes)?,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        Ok(decode(&bytes).map_err(|reason| eprintln!("{}: {reason}", path.display())).ok())
    };
    let (colors, costs) = (sheet("Color")?, sheet("WaypointCost")?);
    if colors.is_none() && costs.is_none() {
        return Ok(None);
    }
    let empty = Sheets::default();
    let mut sheets = Sheets { colors: colors.unwrap_or(empty.colors), costs: costs.unwrap_or(empty.costs) };
    sheets.colors.iter_mut().filter(|color| **color >= COLORS).for_each(|color| *color = 0);
    Ok(Some(sheets))
}

pub fn write(folder: &Path, key: Key, sheets: &Sheets) -> std::io::Result<()> {
    let palettes: [[u8; 3 * 256]; 2] = [palette(color_of), palette(gray_of)];
    for ((kind, pixels), palette) in [("Color", &sheets.colors), ("WaypointCost", &sheets.costs)].iter().zip(palettes) {
        put(&place(folder, kind, key), &encode(pixels, &palette)?)?;
    }
    Ok(())
}

/// A computer that turns off now keeps the old file or the new one, never half of it.
pub fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // Two clients can be open at the same time.
    let written = path.with_extension(format!("{}.written", std::process::id()));
    fs::write(&written, bytes)?;
    fs::rename(&written, path)
}

/// Six steps of red, green and blue.
pub fn color_of(number: u8) -> [u8; 3] {
    if number >= COLORS { [0; 3] } else { [number / 36, number / 6 % 6, number % 6].map(|step| step * 51) }
}

fn gray_of(cost: u8) -> [u8; 3] {
    match cost {
        UNKNOWN => [255, 0, 255],
        BLOCKED => [255, 255, 0],
        gray => [gray; 3],
    }
}

fn palette(of: fn(u8) -> [u8; 3]) -> [u8; 3 * 256] {
    let mut palette = [0; 3 * 256];
    for (color, number) in palette.as_chunks_mut::<3>().0.iter_mut().zip(0..=u8::MAX) {
        *color = of(number);
    }
    palette
}

fn encode(pixels: &[u8], palette: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut bytes = BufWriter::new(Vec::new());
    let mut encoder = png::Encoder::new(&mut bytes, SIDE as u32, SIDE as u32);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(palette);
    encoder.write_header()?.write_image_data(pixels)?;
    bytes.flush()?;
    Ok(bytes.into_inner()?)
}

fn decode(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // The numbers, and not the colors they stand for.
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let info = reader.info();
    let is_ours = info.size() == (SIDE as u32, SIDE as u32)
        && info.color_type == png::ColorType::Indexed
        && info.bit_depth == png::BitDepth::Eight;
    if !is_ours {
        return Err("is not a square of the map".into());
    }
    let mut pixels = vec![0; reader.output_buffer_size().filter(|size| *size == TILES).ok_or("has another size")?];
    reader.next_frame(&mut pixels).map_err(|error| error.to_string())?;
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_comes_back_from_its_files() {
        let folder = std::env::temp_dir().join(format!("kinetix-square-{}", std::process::id()));
        let key = (124, 121, 7);
        assert!(read(&folder, key).unwrap().is_none());
        let mut sheets = Sheets::default();
        (sheets.colors[300], sheets.costs[300], sheets.costs[301]) = (210, 100, BLOCKED);
        write(&folder, key, &sheets).unwrap();
        assert!(folder.join("Minimap_Color_31744_30976_7.png").is_file());
        assert_eq!(read(&folder, key).unwrap(), Some(sheets.clone()));
        // Half of the files, and one with something else in it.
        fs::remove_file(folder.join("Minimap_Color_31744_30976_7.png")).unwrap();
        assert_eq!(read(&folder, key).unwrap().unwrap().costs, sheets.costs);
        fs::write(folder.join("Minimap_WaypointCost_31744_30976_7.png"), b"nothing").unwrap();
        assert!(read(&folder, key).unwrap().is_none());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_image_cut_or_changed_never_stops_the_client() {
        let good = encode(&vec![7; TILES], &palette(color_of)).unwrap();
        assert_eq!(decode(&good).unwrap(), vec![7; TILES]);
        for at in 0..good.len() {
            let _ = decode(&good[..at]);
            let mut bad = good.clone();
            bad[at] ^= 0x55;
            assert!(decode(&bad).is_err() || decode(&bad).unwrap().len() == TILES);
        }
    }

    #[test]
    fn colors_are_the_ones_of_the_official_files() {
        assert_eq!(
            [0, 5, 30, 180, 215, 216].map(color_of),
            [[0; 3], [0, 0, 255], [0, 255, 0], [255, 0, 0], [255; 3], [0; 3]]
        );
        assert_eq!([0, 90, UNKNOWN, BLOCKED].map(gray_of), [[0; 3], [90; 3], [255, 0, 255], [255, 255, 0]]);
    }
}
