// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The pictures of the store, which come from the address that the server says.

use std::collections::HashMap;

use kinetix_net::Downloads;
use kinetix_render::{ImageId, Images, read_png};

/// More names than the store has. After that the first ones are asked for again.
const MOST_NAMES: usize = 800;
const MOST_BYTES: usize = 16 * 1024 * 1024;
/// How large the ones of this folder are, for what is seen in their place.
const SMALL_FOLDER: &str = "13/";
/// A large picture has a place of its own, in the middle of which it is put.
const BANNER: &str = "store-banner";
const BANNER_SIZE: (u32, u32) = (546, 198);
const LARGEST: u32 = 64;
/// What is seen in the place of a picture: a large one and a small one.
const LOADING: [&str; 2] = ["windows/economy/store/loading.png", "windows/economy/store/loading-small.png"];
const MISSING: [&str; 2] = ["windows/economy/store/missing.png", "windows/economy/store/missing-small.png"];

enum Known {
    Asked,
    /// As it came. It is opened again when it lost its place on the card.
    Here(Vec<u8>),
    Missing,
}

#[derive(Default)]
pub struct Remote {
    address: String,
    downloads: Option<Downloads>,
    known: HashMap<String, (u32, Known)>,
    last: u32,
    bytes: usize,
    /// The large one that was drawn last.
    banner: String,
    /// Something that was painted still has to come.
    pub is_waiting: bool,
}

impl Remote {
    /// Where the pictures are. Without an address, or with a wrong one, none is ever seen.
    pub fn follow(&mut self, address: &str) {
        if self.address != address {
            let downloads = (!address.is_empty()).then(|| Downloads::start(address));
            *self = Self { address: address.to_owned(), last: self.last, ..Self::default() };
            self.downloads = downloads.and_then(|started| {
                started.inspect_err(|error| eprintln!("the pictures of the store are not seen: {error}")).ok()
            });
        }
    }

    /// Before everything is painted again.
    pub fn begin(&mut self) {
        self.is_waiting = false;
        while let Some((name, picture)) = self.downloads.as_ref().and_then(Downloads::take) {
            if let Some((_, known)) = self.known.get_mut(&name) {
                self.bytes += picture.as_ref().map_or(0, Vec::len);
                *known = picture.map_or(Known::Missing, Known::Here);
            }
        }
    }

    pub fn picture(&mut self, images: &mut Images, name: &str) -> Option<ImageId> {
        let instead = |images: &mut Images, [large, small]: [&str; 2]| {
            images.load(if name.starts_with(SMALL_FOLDER) { small } else { large }).ok()
        };
        let Some(downloads) = self.downloads.as_ref().filter(|_| !name.is_empty()) else {
            return instead(images, MISSING);
        };
        if let Some((key, known)) = self.known.get_mut(name) {
            match known {
                Known::Asked => self.is_waiting = true,
                Known::Missing => return instead(images, MISSING),
                Known::Here(_) if self.banner == name => return images.drawing(BANNER),
                Known::Here(picture) => {
                    if let Some(image) = images.large_picture(*key) {
                        return Some(image);
                    }
                    let opened = read_png(picture).ok();
                    if let Some((width, height, pixels)) = &opened
                        && (*width > LARGEST || *height > LARGEST)
                    {
                        let (wide, high) = BANNER_SIZE;
                        if images.draw(BANNER, wide, high, centered(*width, *height, pixels, BANNER_SIZE)) {
                            name.clone_into(&mut self.banner);
                            return images.drawing(BANNER);
                        }
                    }
                    let kept = opened.map(|(width, height, pixels)| images.keep_large(*key, width, height, pixels));
                    match kept {
                        Some(Some(image)) => return Some(image),
                        // There are too many on the screen.
                        Some(None) => {}
                        None => *known = Known::Missing,
                    }
                }
            }
            return instead(images, LOADING);
        }
        if self.known.len() >= MOST_NAMES || self.bytes >= MOST_BYTES {
            self.known.clear();
            self.bytes = 0;
        }
        if downloads.ask(name) {
            self.last = self.last.wrapping_add(1);
            self.known.insert(name.to_owned(), (self.last, Known::Asked));
        }
        self.is_waiting = true;
        instead(images, LOADING)
    }
}

/// The middle of a picture in the middle of another size. What is left is transparent.
fn centered(width: u32, height: u32, pixels: &[u8], (wide, high): (u32, u32)) -> Vec<u8> {
    let mut whole = vec![0; (wide * high * 4) as usize];
    // How much is skipped in the picture, and how much in the place.
    let starts = |own: u32, place: u32| (own.saturating_sub(place) / 2, place.saturating_sub(own) / 2);
    let ((skips_x, x), (skips_y, y)) = (starts(width, wide), starts(height, high));
    let (columns, rows) = (width.min(wide), height.min(high));
    for row in 0..rows {
        let from = (((row + skips_y) * width + skips_x) * 4) as usize;
        let to = (((row + y) * wide + x) * 4) as usize;
        let length = (columns * 4) as usize;
        if let (Some(source), Some(target)) = (pixels.get(from..from + length), whole.get_mut(to..to + length)) {
            target.copy_from_slice(source);
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_picture_is_seen_in_the_middle_of_its_place() {
        let pixels = [[1; 4], [2; 4], [3; 4], [4; 4]].concat();
        assert_eq!(centered(4, 1, &pixels, (2, 1)), [[2; 4], [3; 4]].concat());
        assert_eq!(centered(2, 2, &pixels, (4, 2))[..16], [[0; 4], [1; 4], [2; 4], [0; 4]].concat());
    }

    #[test]
    fn without_an_address_nothing_is_asked_for() {
        let mut images = Images::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/images"));
        let mut remote = Remote::default();
        for address in ["", "http://example.com", "nothing"] {
            remote.follow(address);
            remote.begin();
            remote.picture(&mut images, "64/a.png");
            assert!(!remote.is_waiting && remote.known.is_empty());
        }
    }
}
