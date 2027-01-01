// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Seek};
use std::path::{Path, PathBuf};

use crate::RenderError;
use crate::atlas::Atlas;
use crate::pictures::{BLOCK, LARGE, LARGE_BLOCKS, MOST_BLOCKS, PICTURE, Pictures, halved};

/// How large the texture of interface images can become: 64 MB on the graphics card. It only has the height
/// that is used.
pub(crate) const SIZE: (u32, u32) = (2048, 8192);
/// It grows by this much: 4 MB.
pub(crate) const STEP: u32 = 512;
const LARGEST_IMAGE: u32 = 544;
/// Of what does not come with the client.
const LARGEST_PICTURE: u32 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(usize);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The images of the interface, each read once.
pub struct Images {
    folder: PathBuf,
    /// Where the names that begin in another way are.
    others: Vec<(String, PathBuf)>,
    known: HashMap<String, ImageId>,
    /// What the client draws by itself, by its name.
    drawings: HashMap<String, ImageId>,
    regions: Vec<Region>,
    pictures: Pictures,
    /// Where each of the pictures is.
    picture_ids: Vec<ImageId>,
    /// The same for the ones that do not come with the game.
    large: Pictures,
    large_ids: Vec<ImageId>,
    pub(crate) atlas: Atlas,
}

impl Images {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            others: Vec::new(),
            known: HashMap::new(),
            drawings: HashMap::new(),
            regions: Vec::new(),
            pictures: Pictures::new(MOST_BLOCKS),
            picture_ids: Vec::new(),
            large: Pictures::new(LARGE_BLOCKS),
            large_ids: Vec::new(),
            atlas: Atlas::new(SIZE),
        }
    }

    /// Names that begin with `start` come from another folder.
    pub fn add_folder(&mut self, start: &str, folder: PathBuf) {
        self.others.push((format!("{start}/"), folder));
    }

    pub fn load(&mut self, name: &str) -> Result<ImageId, RenderError> {
        if let Some(&id) = self.known.get(name) {
            return Ok(id);
        }
        let other = self.others.iter().find_map(|(start, folder)| Some(folder.join(name.strip_prefix(start)?)));
        let path = other.unwrap_or_else(|| self.folder.join(name));
        let failed = |reason: String| RenderError::Image { path: path.clone(), reason };
        // A name from an addon must not reach other folders, nor another computer.
        let is_plain = |part: &str| !part.is_empty() && !matches!(part, "." | "..") && !part.contains(['\\', ':']);
        if !name.split('/').all(is_plain) {
            return Err(failed("is not the name of an image in a folder".into()));
        }
        let (width, height, pixels) = decode(&path).map_err(failed)?;
        let place = self.atlas.insert(width, height, pixels).ok_or_else(|| failed("too many images".into()))?;
        let id = self.add_region(Region { x: place.0, y: place.1, width, height });
        self.known.insert(name.to_owned(), id);
        Ok(id)
    }

    fn add_region(&mut self, region: Region) -> ImageId {
        self.regions.push(region);
        ImageId(self.regions.len() - 1)
    }

    /// Before everything is painted again. Pictures that are not asked for in a frame can lose their place.
    pub fn next_frame(&mut self) {
        self.pictures.next_frame();
        self.large.next_frame();
    }

    /// A picture that was kept, by its number.
    pub fn picture(&mut self, key: u32) -> Option<ImageId> {
        let index = self.pictures.find(key)?;
        self.picture_ids.get(index).copied()
    }

    /// Keeps a small picture that does not come from a file of the interface. One twice as large becomes half of it.
    /// `None` when it has another size, or when there are too many on the screen.
    pub fn keep_picture(&mut self, key: u32, width: u32, height: u32, pixels: Vec<u8>) -> Option<ImageId> {
        if self.pictures.needs_block()
            && let Some((x, y)) = self.atlas.reserve(BLOCK * PICTURE, BLOCK * PICTURE)
        {
            self.pictures.add_block();
            for number in 0..BLOCK * BLOCK {
                let (x, y) = (x + number % BLOCK * PICTURE, y + number / BLOCK * PICTURE);
                let id = self.add_region(Region { x, y, width: PICTURE, height: PICTURE });
                self.picture_ids.push(id);
            }
        }
        let (mut width, mut height, mut pixels) = (width, height, pixels);
        if width.max(height) == 2 * PICTURE {
            pixels = halved(width, height, &pixels);
            (width, height) = (width / 2, height / 2);
        }
        if width > PICTURE || height > PICTURE || pixels.len() != (width * height * 4) as usize {
            return None;
        }
        let index = self.pictures.take(key)?;
        let id = self.picture_ids.get(index).copied()?;
        let place = self.region(id)?;
        self.atlas.replace(place, bottom_right(width, height, &pixels));
        Some(id)
    }

    /// A picture that did not come with the game, by its number.
    pub fn large_picture(&mut self, key: u32) -> Option<ImageId> {
        let index = self.large.find(key)?;
        self.large_ids.get(index).copied()
    }

    /// Keeps one of those, of any size that fits in its place. `None` when there are too many on the screen.
    pub fn keep_large(&mut self, key: u32, width: u32, height: u32, pixels: Vec<u8>) -> Option<ImageId> {
        if !(1..=LARGE).contains(&width)
            || !(1..=LARGE).contains(&height)
            || pixels.len() != (width * height * 4) as usize
        {
            return None;
        }
        if self.large.needs_block()
            && let Some((x, y)) = self.atlas.reserve(BLOCK * LARGE, BLOCK * LARGE)
        {
            self.large.add_block();
            for number in 0..BLOCK * BLOCK {
                let (x, y) = (x + number % BLOCK * LARGE, y + number / BLOCK * LARGE);
                let id = self.add_region(Region { x, y, width: LARGE, height: LARGE });
                self.large_ids.push(id);
            }
        }
        let index = self.large.take(key)?;
        let id = self.large_ids.get(index).copied()?;
        let region = self.regions.get_mut(id.0)?;
        (region.width, region.height) = (width, height);
        self.atlas.replace(*region, pixels);
        Some(id)
    }

    /// Keeps a picture that is drawn again and again, always with the same size. False when it does not fit.
    pub fn draw(&mut self, name: &str, width: u32, height: u32, pixels: Vec<u8>) -> bool {
        if pixels.len() != (width * height * 4) as usize {
            return false;
        }
        let known = self.drawings.get(name).and_then(|id| self.region(*id));
        let place = known.or_else(|| {
            let (x, y) = self.atlas.reserve(width, height)?;
            let region = Region { x, y, width, height };
            let id = self.add_region(region);
            self.drawings.insert(name.to_owned(), id);
            Some(region)
        });
        let place = place.filter(|place| (place.width, place.height) == (width, height));
        if let Some(place) = place {
            self.atlas.replace(place, pixels);
        }
        place.is_some()
    }

    pub fn drawing(&self, name: &str) -> Option<ImageId> {
        self.drawings.get(name).copied()
    }

    pub fn size(&self, id: ImageId) -> (u32, u32) {
        self.regions.get(id.0).map_or((0, 0), |region| (region.width, region.height))
    }

    pub(crate) fn region(&self, id: ImageId) -> Option<Region> {
        self.regions.get(id.0).copied()
    }
}

/// The picture in the corner of its place where the game puts what is smaller, with nothing around it.
fn bottom_right(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut whole = vec![0; (PICTURE * PICTURE * 4) as usize];
    let lines = whole.as_chunks_mut::<{ (PICTURE * 4) as usize }>().0.iter_mut().skip((PICTURE - height) as usize);
    for (line, given) in lines.zip(pixels.chunks_exact((width * 4).max(1) as usize)) {
        if let Some(end) = line.get_mut(((PICTURE - width) * 4) as usize..) {
            end.copy_from_slice(given);
        }
    }
    whole
}

/// Width, height and pixels of an image that does not go to the card, such as the one of the pointer.
pub fn read_image(path: &Path) -> Result<(u32, u32, Vec<u8>), RenderError> {
    decode(path).map_err(|reason| RenderError::Image { path: path.to_owned(), reason })
}

/// The same for one that came from somewhere else, as it was sent.
pub fn read_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    decode_from(Cursor::new(bytes), LARGEST_PICTURE)
}

fn decode(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    decode_from(BufReader::new(file), LARGEST_IMAGE)
}

fn decode_from(from: impl BufRead + Seek, largest: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(from);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let (width, height) = reader.info().size();
    if width > largest || height > largest {
        return Err(format!("{width}x{height} is larger than {largest}x{largest}"));
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let frame = reader.next_frame(&mut buffer).map_err(|error| error.to_string())?;
    buffer.truncate(frame.buffer_size());
    let pixels = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => {
            buffer.as_chunks::<2>().0.iter().flat_map(|&[gray, alpha]| [gray, gray, gray, alpha]).collect()
        }
        other => return Err(format!("unexpected colors {other:?}")),
    };
    Ok((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_never_leaves_its_folder() {
        let mut images = Images::new("images");
        images.add_folder("addons/mine", PathBuf::from("mine"));
        let reason = |images: &mut Images, name: &str| images.load(name).unwrap_err().to_string();
        for name in
            ["../a.png", "addons/mine/../a.png", "C:/a.png", "\\\\computer\\a.png", "//computer/a.png", "a//b.png", ""]
        {
            let reason = reason(&mut images, name);
            assert!(reason.contains("is not the name of an image"), "{name}: {reason}");
        }
        assert!(!reason(&mut images, "addons/mine/a.png").contains("is not the name"));
    }

    /// The images do not come with the code, so there is nothing to see without them.
    #[test]
    fn every_image_of_the_interface_and_all_the_pictures_fit() {
        let folder = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/images"));
        let mut images = Images::new(&folder);
        let mut folders = vec![folder.clone()];
        while let Some(inside) = folders.pop() {
            for entry in std::fs::read_dir(inside).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(&folder).unwrap().to_string_lossy().replace('\\', "/");
                    images.load(&name).unwrap();
                }
            }
        }
        for _ in 0..MOST_BLOCKS {
            images.atlas.reserve(BLOCK * PICTURE, BLOCK * PICTURE).unwrap();
        }
        images.atlas.reserve(BLOCK * LARGE, BLOCK * LARGE).unwrap();
        // The large one of the first page of the store.
        images.atlas.reserve(576, 200).unwrap();
        // The rest is for the addons.
        assert!(images.atlas.used() <= SIZE.1 / 2, "{}", images.atlas.used());
    }

    #[test]
    fn what_came_from_somewhere_else_is_as_large_as_it_was() {
        let mut images = Images::new("images");
        images.next_frame();
        let id = images.keep_large(7, 13, 13, vec![9; 13 * 13 * 4]).unwrap();
        assert_eq!((images.large_picture(7), images.size(id)), (Some(id), (13, 13)));
        let other = images.keep_large(8, 64, 64, vec![9; 64 * 64 * 4]).unwrap();
        assert!(other != id && images.size(other) == (64, 64));
        assert!(images.keep_large(9, 65, 1, vec![0; 65 * 4]).is_none());
        assert!(images.keep_large(9, 1, 1, vec![0; 3]).is_none() && images.keep_large(9, 0, 0, vec![]).is_none());
        assert!(read_png(b"not a picture").is_err());
    }

    #[test]
    fn what_is_drawn_again_stays_in_one_place() {
        let mut images = Images::new("images");
        assert!(images.draw("map", 100, 90, vec![1; 36_000]));
        let id = images.drawing("map").unwrap();
        assert!(images.draw("map", 100, 90, vec![2; 36_000]) && images.drawing("map") == Some(id));
        // Only the last one goes to the card.
        assert!(images.atlas.pending.len() == 1 && images.atlas.pending[0].pixels[0] == 2);
        assert!(!images.draw("map", 90, 100, vec![2; 36_000]) && !images.draw("other", 90, 100, vec![2; 3]));
        assert_eq!(images.drawing("other"), None);
    }

    #[test]
    fn a_picture_of_the_game_has_its_place_until_others_need_it() {
        let mut images = Images::new("images");
        images.next_frame();
        assert_eq!(images.picture(7), None);
        let id = images.keep_picture(7, 64, 32, vec![255; 64 * 32 * 4]).unwrap();
        assert_eq!((images.picture(7), images.size(id)), (Some(id), (32, 32)));
        // Half of it, at the bottom.
        let pixels = &images.atlas.pending[0].pixels;
        assert_eq!((pixels.len(), pixels[0], pixels[32 * 32 * 4 - 1]), (32 * 32 * 4, 0, 255));
        assert_eq!(images.keep_picture(8, 100, 100, vec![0; 40_000]), None);
        assert_eq!(images.keep_picture(8, 32, 32, vec![0; 3]), None);
    }
}
