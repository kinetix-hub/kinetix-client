// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Hinting, Metrics, Shaping,
    SwashCache, SwashContent, Weight, Wrap, fontdb,
};

use crate::atlas::Atlas;
use crate::letter::Fitting;

/// Side of the texture of letters: 1 MB on the graphics card.
pub(crate) const SIDE: u32 = 1024;
/// Smaller letters are smoothed, because their shapes do not fit in so few pixels. The official client does the same.
const LEAST_SHARP: f32 = 10.0;
/// How many times a text is broken into lines until it fits.
const TRIES: usize = 8;

type Fittings = HashMap<(fontdb::ID, u32), Option<Fitting>>;

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Families in order of preference; the first one that is installed is used.
    pub families: Arc<[String]>,
    /// Height of the letters in screen pixels.
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub wrap: bool,
    /// Ends with "..." what does not fit in the width.
    pub ellipsis: bool,
    /// What is between two `*` is marked, and the `*` are not seen.
    pub marks: bool,
}

pub(crate) struct PlacedGlyph {
    pub key: CacheKey,
    pub x: i32,
    pub y: i32,
    pub is_marked: bool,
}

/// A text ready to be drawn, in screen pixels.
pub struct TextBlock {
    pub(crate) glyphs: Vec<PlacedGlyph>,
    pub width: f32,
    pub height: f32,
    /// Byte where the second line begins, when the first paragraph was broken.
    second: Option<usize>,
    /// Letters until the end of each line, and how wide the line is.
    lines: Vec<(usize, f32)>,
}

impl TextBlock {
    /// Moves each line to the right by part of what it lacks to be as wide as the widest: half of it to be centered.
    pub fn aligned(mut self, share: f32) -> Self {
        let mut start = 0;
        for &(end, width) in &self.lines {
            let across = ((self.width - width) * share).round() as i32;
            self.glyphs.get_mut(start..end).into_iter().flatten().for_each(|glyph| glyph.x += across);
            start = end;
        }
        self
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GlyphSlot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
}

/// Loads fonts, measures texts and keeps the letters already drawn.
pub struct Fonts {
    system: FontSystem,
    raster: SwashCache,
    slots: HashMap<CacheKey, Option<GlyphSlot>>,
    /// By font and size. `None` when the font cannot be drawn without smoothing.
    fittings: Fittings,
    widenings: HashMap<(fontdb::ID, u32, u16), f32>,
    pub(crate) atlas: Atlas,
}

impl Fonts {
    /// Only these files are read: listing every font of the system takes time and memory. The free font that comes with
    /// the client covers what they lack, and is always there.
    pub fn load(files: &[PathBuf]) -> Self {
        let mut database = fontdb::Database::new();
        for file in files.iter().filter(|file| file.exists()) {
            // One broken font must not stop the others.
            let _ = database.load_font_file(file);
        }
        for font in [dejavu::sans::regular(), dejavu::sans::bold()] {
            database.load_font_source(fontdb::Source::Binary(Arc::new(font)));
        }
        Self {
            system: FontSystem::new_with_locale_and_db("en-US".into(), database),
            raster: SwashCache::new(),
            slots: HashMap::new(),
            fittings: HashMap::new(),
            widenings: HashMap::new(),
            atlas: Atlas::new((SIDE, SIDE)),
        }
    }

    pub fn layout(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> TextBlock {
        // Fonts are made to fit whole sizes.
        let size = if style.size >= LEAST_SHARP { style.size.round() } else { style.size.max(1.0) };
        let mut buffer = Buffer::new_empty(Metrics::new(size, style.line_height.max(1.0)));
        // Letters start on whole pixels, which keeps small text sharp.
        buffer.set_hinting(Hinting::Enabled);
        buffer.set_wrap(if style.wrap { Wrap::WordOrGlyph } else { Wrap::None });
        if style.ellipsis && width.is_some() {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        }
        let family = self.installed(&style.families);
        let attributes = Attrs::new().family(Family::Name(&family)).weight(Weight(style.weight));
        if style.marks {
            let parts = text.split('*').enumerate();
            let parts = parts.map(|(place, part)| (part, attributes.clone().metadata(place % 2)));
            buffer.set_rich_text(parts, &attributes, Shaping::Advanced, None);
        } else {
            buffer.set_text(text, &attributes, Shaping::Advanced, None);
        }

        // Lines are broken by the widths written in the font, and the letters fitted to the pixels can be wider. What
        // passed the limit is broken again with less room.
        let mut room = width;
        for _ in 0..TRIES {
            buffer.set_size(room, None);
            buffer.shape_until_scroll(&mut self.system, false);
            let block = self.place(&buffer, style.wrap);
            match (width, room) {
                (Some(width), Some(now)) if (style.wrap || style.ellipsis) && block.width > width && now > 1.0 => {
                    room = Some((now - (block.width - width)).max(1.0));
                }
                _ => return block,
            }
        }
        self.place(&buffer, style.wrap)
    }

    /// Lays out a text whose first line begins at the left and the others `indent` pixels further.
    pub fn layout_hanging(&mut self, text: &str, style: &TextStyle, width: f32, indent: f32) -> TextBlock {
        let (first, others) = text.split_once('\n').map_or((text, None), |(first, others)| (first, Some(others)));
        let mut block = self.layout(first, style, Some(width));
        let mut rest = String::new();
        if let Some((line, left)) = block.second.and_then(|place| first.split_at_checked(place)) {
            block = self.layout(line, &TextStyle { wrap: false, ..style.clone() }, None);
            rest.push_str(left);
        }
        if let Some(others) = others {
            if !rest.is_empty() {
                rest.push('\n');
            }
            rest.push_str(others);
        }
        if !rest.is_empty() {
            let below = self.layout(&rest, style, Some((width - indent).max(1.0)));
            let (across, down) = (indent.round() as i32, block.height.round() as i32);
            let moved = |glyph: PlacedGlyph| PlacedGlyph { x: glyph.x + across, y: glyph.y + down, ..glyph };
            let before = block.glyphs.len();
            block.lines.extend(below.lines.iter().map(|(end, width)| (before + end, width + indent)));
            block.glyphs.extend(below.glyphs.into_iter().map(moved));
            block.width = block.width.max(below.width + indent);
            block.height += below.height;
        }
        block
    }

    /// A space where a line was broken takes no room; in a field, a space at the end does.
    fn place(&mut self, buffer: &Buffer, wraps: bool) -> TextBlock {
        let mut block = TextBlock { glyphs: Vec::new(), width: 0.0, height: 0.0, second: None, lines: Vec::new() };
        for (index, run) in buffer.layout_runs().enumerate() {
            if index == 1 && run.line_i == 0 {
                block.second = run.glyphs.first().map(|glyph| glyph.start);
            }
            let (mut moved, mut wide) = (0.0, 0.0_f32);
            for glyph in run.glyphs {
                let placed = glyph.physical((moved, run.line_y.round()), 1.0);
                let widening = self.widening(placed.cache_key);
                // The line says how wide the letters are in the font, and not where they end on the pixels.
                let own = if f32::from_bits(placed.cache_key.font_size_bits) < LEAST_SHARP {
                    glyph.w
                } else {
                    glyph.w.round()
                };
                let is_space = run.text.get(glyph.start..glyph.end).is_some_and(|text| text.trim().is_empty());
                if !wraps || !is_space {
                    wide = wide.max(glyph.x + moved + own + widening);
                }
                moved += widening;
                block.glyphs.push(PlacedGlyph {
                    key: placed.cache_key,
                    x: placed.x,
                    y: placed.y,
                    is_marked: glyph.metadata == 1,
                });
            }
            block.width = block.width.max(wide);
            block.lines.push((block.glyphs.len(), wide));
            block.height = block.height.max(run.line_top + run.line_height);
        }
        block.width = block.width.ceil();
        block
    }

    fn widening(&mut self, key: CacheKey) -> f32 {
        if f32::from_bits(key.font_size_bits) < LEAST_SHARP {
            return 0.0;
        }
        let Self { system, fittings, widenings, .. } = self;
        *widenings.entry((key.font_id, key.font_size_bits, key.glyph_id)).or_insert_with(|| {
            let widening =
                with_fitting(system, fittings, key, |fitting, font, index| fitting.widening(font, index, key.glyph_id));
            widening.unwrap_or(0.0)
        })
    }

    fn installed(&self, families: &[String]) -> String {
        let has = |name: &&String| {
            self.system.db().faces().any(|face| face.families.iter().any(|(family, _)| family == *name))
        };
        let first =
            || self.system.db().faces().next().and_then(|face| face.families.first()).map(|(family, _)| family.clone());
        families.iter().find(has).cloned().or_else(first).unwrap_or_default()
    }

    pub(crate) fn glyph(&mut self, key: CacheKey) -> Option<GlyphSlot> {
        if let Some(slot) = self.slots.get(&key) {
            return *slot;
        }
        let slot = self.draw_glyph(key);
        self.slots.insert(key, slot);
        slot
    }

    fn draw_glyph(&mut self, key: CacheKey) -> Option<GlyphSlot> {
        if f32::from_bits(key.font_size_bits) >= LEAST_SHARP
            && let Some(drawn) = self.draw_sharp(key)
        {
            return drawn;
        }
        let image = self.raster.get_image_uncached(&mut self.system, key)?;
        let (width, height) = (image.placement.width, image.placement.height);
        if width == 0 || height == 0 {
            return None;
        }
        let pixels = match image.content {
            SwashContent::Mask => image.data,
            // Colored letters are drawn by their shape until there is a need for them.
            SwashContent::Color | SwashContent::SubpixelMask => {
                image.data.as_chunks::<4>().0.iter().map(|&[.., alpha]| alpha).collect()
            }
        };
        let (x, y) = self.atlas.insert(width, height, pixels)?;
        Some(GlyphSlot { x, y, width, height, left: image.placement.left, top: image.placement.top })
    }

    /// `None` when the font cannot be drawn this way, and nothing inside when the letter is empty.
    fn draw_sharp(&mut self, key: CacheKey) -> Option<Option<GlyphSlot>> {
        let letter = with_fitting(&self.system, &mut self.fittings, key, |fitting, font, index| {
            fitting.draw(font, index, key.glyph_id)
        })?;
        Some(letter.and_then(|letter| {
            let (width, height) = (letter.width, letter.height);
            let (x, y) = self.atlas.insert(width, height, letter.pixels)?;
            Some(GlyphSlot { x, y, width, height, left: letter.left, top: letter.top })
        }))
    }

    /// Forgets the letters of a size no longer in use. Every frame after it draws them again.
    pub fn forget_glyphs(&mut self) {
        self.slots.clear();
        self.fittings.clear();
        self.widenings.clear();
        self.atlas.clear();
    }
}

fn with_fitting<T>(
    system: &FontSystem,
    fittings: &mut Fittings,
    key: CacheKey,
    action: impl FnOnce(&Fitting, &[u8], u32) -> T,
) -> Option<T> {
    let size = key.font_size_bits;
    system.db().with_face_data(key.font_id, |font, index| {
        let fitting = fittings.entry((key.font_id, size));
        fitting
            .or_insert_with(|| Fitting::new(font, index, f32::from_bits(size)))
            .as_ref()
            .map(|it| action(it, font, index))
    })?
}

#[cfg(test)]
mod tests;
