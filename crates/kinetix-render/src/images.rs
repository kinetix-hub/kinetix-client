// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use crate::RenderError;
use crate::atlas::Atlas;

/// Side of the texture of interface images: 4 MB on the graphics card.
pub(crate) const SIDE: u32 = 1024;
const LARGEST_IMAGE: u32 = 512;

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
    known: HashMap<String, ImageId>,
    regions: Vec<Region>,
    pub(crate) atlas: Atlas,
}

impl Images {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into(), known: HashMap::new(), regions: Vec::new(), atlas: Atlas::new(SIDE) }
    }

    pub fn load(&mut self, name: &str) -> Result<ImageId, RenderError> {
        if let Some(&id) = self.known.get(name) {
            return Ok(id);
        }
        let path = self.folder.join(name);
        let failed = |reason: String| RenderError::Image { path: path.clone(), reason };
        let (width, height, pixels) = decode(&path).map_err(failed)?;
        let place = self.atlas.insert(width, height, pixels).ok_or_else(|| failed("too many images".into()))?;
        let id = ImageId(self.regions.len());
        self.regions.push(Region { x: place.0, y: place.1, width, height });
        self.known.insert(name.to_owned(), id);
        Ok(id)
    }

    pub fn size(&self, id: ImageId) -> (u32, u32) {
        self.regions.get(id.0).map_or((0, 0), |region| (region.width, region.height))
    }

    pub(crate) fn region(&self, id: ImageId) -> Option<Region> {
        self.regions.get(id.0).copied()
    }
}

fn decode(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let (width, height) = reader.info().size();
    if width > LARGEST_IMAGE || height > LARGEST_IMAGE {
        return Err(format!("{width}x{height} is larger than {LARGEST_IMAGE}x{LARGEST_IMAGE}"));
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
