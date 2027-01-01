// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{self, Read as _, Write};

use lzma_rs::decompress::{Options, UnpackedSize};

/// Pixels of each side of a sheet.
const SIDE: u32 = 384;
const PIXELS: usize = (SIDE * SIDE * 4) as usize;
/// A sheet and the largest header a picture can have before it.
const MOST_BYTES: usize = PIXELS + 4096;
const DICTIONARY: usize = 64 << 20;
const TRANSPARENT: [u8; 3] = [0xff, 0x00, 0xff];

/// A picture ready to be drawn: red, green, blue and alpha, with the colors already multiplied by the alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// An open sheet, as it is in the file: from the last line to the first, blue before red.
pub(crate) struct Sheet {
    bytes: Vec<u8>,
    start: usize,
}

impl Sheet {
    pub fn read(file: &[u8]) -> Result<Self, String> {
        let bytes = unpack(file, MOST_BYTES)?;
        let start = bytes.get(10..14).and_then(|bytes| bytes.try_into().ok()).map(u32::from_le_bytes);
        let start = start.ok_or("the picture is empty")? as usize;
        if start.checked_add(PIXELS).is_none_or(|end| end > bytes.len()) {
            return Err("the picture is smaller than a sheet".into());
        }
        Ok(Self { bytes, start })
    }

    /// The sprite in a position, counted by lines from the top left.
    pub fn sprite(&self, position: u32, (width, height): (u32, u32)) -> Option<Sprite> {
        let columns = SIDE / width;
        let (left, top) = (position % columns * width, position / columns * height);
        if top + height > SIDE {
            return None;
        }
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in top..top + height {
            let line = self.start + (((SIDE - 1 - y) * SIDE + left) * 4) as usize;
            let line = self.bytes.get(line..line + width as usize * 4)?;
            for &[blue, green, red, alpha] in line.as_chunks::<4>().0 {
                let color = [red, green, blue];
                let alpha = if color == TRANSPARENT { 0 } else { alpha };
                pixels.extend(color.map(|part| ((u32::from(part) * u32::from(alpha) + 127) / 255) as u8));
                pixels.push(alpha);
            }
        }
        Some(Sprite { width, height, pixels })
    }
}

/// The picture inside a file of the game, which has at most so many bytes.
pub(crate) fn unpack(file: &[u8], most: usize) -> Result<Vec<u8>, String> {
    let mut picture = Limited { bytes: Vec::with_capacity(most.min(MOST_BYTES)), most };
    // The size in the header is the one of the compressed data, which is of no use; the data says where it ends.
    let options = Options {
        unpacked_size: UnpackedSize::ReadHeaderButUseProvided(None),
        memlimit: Some(DICTIONARY),
        allow_incomplete: false,
    };
    let mut compressed = io::BufReader::new(skip_header(file).ok_or("its header is wrong")?);
    lzma_rs::lzma_decompress_with_options(&mut compressed, &mut picture, &options)
        .map_err(|error| format!("{error:?}"))?;
    Ok(picture.bytes)
}

/// Zeros, two fixed bytes and two sizes written in groups of seven bits come before the compressed data.
fn skip_header(file: &[u8]) -> Option<&[u8]> {
    let fixed = file.iter().position(|&byte| byte != 0)?;
    let after_size = |bytes: &'_ [u8]| bytes.iter().position(|byte| byte & 0x80 == 0).map(|end| end + 1);
    let sizes = file.get(fixed + 2..)?;
    let packed = sizes.get(after_size(sizes)?..)?;
    packed.get(after_size(packed)?..)
}

/// Refuses more than it should have, so that a bad file cannot fill the memory.
struct Limited {
    bytes: Vec<u8>,
    most: usize,
}

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + bytes.len() > self.most {
            return Err(io::Error::other("the picture is too large"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads a whole file into memory that is used again for the next one.
pub(crate) fn read_file(path: &std::path::Path, into: &mut Vec<u8>) -> io::Result<()> {
    into.clear();
    std::fs::File::open(path)?.take(MOST_BYTES as u64 * 2).read_to_end(into)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sheet file in which each pixel says its place: red is the column, green the line.
    pub fn file() -> Vec<u8> {
        let mut picture = vec![0; 54];
        picture[10] = 54;
        for y in (0..SIDE).rev() {
            for x in 0..SIDE {
                let pixel = if x == 1 && y == 0 { [0xff, 0, 0xff, 0xff] } else { [0, y as u8, x as u8, 0xff] };
                picture.extend(pixel);
            }
        }
        let mut data = Vec::new();
        lzma_rs::lzma_compress(&mut picture.as_slice(), &mut data).unwrap();
        let mut file = vec![0; 24];
        file.extend([0x70, 0x0a, 0xfa, 0x80, 0x24, 0x80, 0x80, 0x01]);
        file.extend(data);
        file
    }

    #[test]
    fn sprites_come_from_their_place_with_the_right_colors() {
        let sheet = Sheet::read(&file()).unwrap();
        let first = sheet.sprite(0, (32, 32)).unwrap();
        assert_eq!(first.pixels[..12], [0, 0, 0, 255, 0, 0, 0, 0, 2, 0, 0, 255]);
        // The second line of sprites of 64 pixels starts with the seventh.
        let seventh = sheet.sprite(7, (64, 64)).unwrap();
        assert_eq!((seventh.width, seventh.pixels.len()), (64, 64 * 64 * 4));
        assert_eq!(seventh.pixels[..4], [64, 64, 0, 255]);
        assert!(sheet.sprite(35, (64, 64)).is_some() && sheet.sprite(36, (64, 64)).is_none());
    }

    #[test]
    fn a_bad_file_gives_an_error() {
        let good = file();
        for at in (0..good.len()).step_by(good.len() / 12 + 1) {
            assert!(Sheet::read(&good[..at]).is_err(), "cut at {at}");
            let mut bad = good.clone();
            bad[at] ^= 0x5a;
            let _ = Sheet::read(&bad);
        }
    }
}
