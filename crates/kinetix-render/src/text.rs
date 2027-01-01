// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Hinting, Metrics, Shaping,
    SwashCache, SwashContent, Weight, Wrap, fontdb,
};

mod colored;

pub use self::colored::Colored;
use crate::atlas::Atlas;
use crate::geometry::{Color, Point, Rect};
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
    pub marks: Marks,
}

/// How some words of a text are told apart. The marks around them are not seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Marks {
    #[default]
    None,
    /// What is between two `*`.
    Stars,
    /// What says its color, as in `{#f0f000|these words}`.
    Colors,
}

pub(crate) struct PlacedGlyph {
    pub key: CacheKey,
    pub x: i32,
    pub y: i32,
    /// Which marked part it belongs to.
    pub mark: Option<usize>,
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
    /// Where each marked part is, by its order. One that was broken has a place in each line.
    marks: Vec<(usize, Rect)>,
    /// The color of each marked part, when they have their own.
    pub(crate) colors: Vec<Color>,
}

impl TextBlock {
    /// Gives each marked part its own color.
    pub fn colored(self, colors: &[Color]) -> Self {
        Self { colors: colors.to_vec(), ..self }
    }

    /// The marked part at this point, counted from the corner of the text.
    pub fn mark_at(&self, at: Point) -> Option<usize> {
        self.marks.iter().find(|(_, place)| place.contains(at)).map(|(mark, _)| *mark)
    }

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
        match style.marks {
            Marks::None => return self.layout_marked(text, &[], style, width),
            Marks::Colors => {
                let Colored { text, places, colors } = Colored::read(text);
                return self.layout_marked(&text, &places, style, width).colored(&colors);
            }
            Marks::Stars => {}
        }
        let (mut plain, mut marks) = (String::with_capacity(text.len()), Vec::new());
        for (place, part) in text.split('*').enumerate() {
            let start = plain.len();
            plain.push_str(part);
            if place % 2 == 1 {
                marks.push(start..plain.len());
            }
        }
        self.layout_marked(&plain, &marks, style, width)
    }

    /// Lays out a text that can be written in, without marks. Says also the corner of each of its letters and where one
    /// more would go: one place more than letters.
    pub fn layout_written(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (TextBlock, Vec<Point>) {
        let (buffer, mut block) = self.shape(text, &[], style, width);
        let places = self.places(&buffer, text);
        // A line that was only begun is also seen.
        let last = places.last().map_or(0.0, |place| place.y);
        block.height = block.height.max(last + style.line_height.max(1.0));
        (block, places)
    }

    fn places(&mut self, buffer: &Buffer, text: &str) -> Vec<Point> {
        let paragraphs: Vec<_> = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        let mut places: Vec<Option<Point>> = vec![None; text.len() + 1];
        let mut put = |at: usize, place: Point| places.get_mut(at).into_iter().for_each(|old| *old = Some(place));
        let mut below = 0.0;
        for run in buffer.layout_runs() {
            let start = paragraphs.get(run.line_i).copied().unwrap_or_default();
            let (mut moved, mut end, mut next) = (0.0, 0.0, start + run.glyphs.first().map_or(0, |glyph| glyph.start));
            for glyph in run.glyphs {
                let key = glyph.physical((0.0, 0.0), 1.0).cache_key;
                let widening = self.widening(key);
                put(start + glyph.start, Point { x: glyph.x + moved, y: run.line_top });
                end = glyph.x + moved + advance(key, glyph.w) + widening;
                next = start + glyph.end;
                moved += widening;
            }
            // When the line was broken here, the first letter of the next one says where it is.
            put(next, Point { x: end, y: run.line_top });
            below = run.line_top + run.line_height;
        }
        let mut last = None;
        let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        ends.map(|at| {
            let is_line = paragraphs.contains(&at);
            let found = places.get(at).copied().flatten();
            last = found.or_else(|| is_line.then_some(Point { x: 0.0, y: below })).or(last);
            last.unwrap_or_default()
        })
        .collect()
    }

    /// The marks are in order and in bytes of the text.
    fn layout_marked(
        &mut self,
        text: &str,
        marks: &[Range<usize>],
        style: &TextStyle,
        width: Option<f32>,
    ) -> TextBlock {
        self.shape(text, marks, style, width).1
    }

    fn shape(
        &mut self,
        text: &str,
        marks: &[Range<usize>],
        style: &TextStyle,
        width: Option<f32>,
    ) -> (Buffer, TextBlock) {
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
        if marks.is_empty() {
            buffer.set_text(text, &attributes, Shaping::Advanced, None);
        } else {
            let (mut parts, mut end) = (Vec::new(), 0);
            for (mark, place) in marks.iter().enumerate() {
                parts.push((text.get(end..place.start).unwrap_or_default(), attributes.clone()));
                parts.push((text.get(place.clone()).unwrap_or_default(), attributes.clone().metadata(mark + 1)));
                end = place.end;
            }
            parts.push((text.get(end..).unwrap_or_default(), attributes.clone()));
            buffer.set_rich_text(parts, &attributes, Shaping::Advanced, None);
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
                _ => return (buffer, block),
            }
        }
        let block = self.place(&buffer, style.wrap);
        (buffer, block)
    }

    /// Lays out a text whose first line begins at the left and the others `indent` pixels further.
    /// The marks are in order and in bytes of the text.
    pub fn layout_hanging(
        &mut self,
        text: &str,
        marks: &[Range<usize>],
        style: &TextStyle,
        width: f32,
        indent: f32,
    ) -> TextBlock {
        // What is left of each mark in a part of the text, which keeps its order.
        let within = |part: Range<usize>| -> Vec<_> {
            let inside = |place: usize| place.clamp(part.start, part.end) - part.start;
            marks.iter().map(|mark| inside(mark.start)..inside(mark.end)).collect()
        };
        let first = text.split('\n').next().unwrap_or_default();
        let mut block = self.layout_marked(first, &within(0..first.len()), style, Some(width));
        let mut rest = first.len() + 1;
        if let Some((place, line)) = block.second.and_then(|place| Some((place, first.get(..place)?))) {
            let whole = TextStyle { wrap: false, ..style.clone() };
            block = self.layout_marked(line, &within(0..place), &whole, None);
            rest = place;
        }
        if let Some(left) = text.get(rest..).filter(|left| !left.is_empty()) {
            let below = self.layout_marked(left, &within(rest..text.len()), style, Some((width - indent).max(1.0)));
            let (across, down) = (indent.round() as i32, block.height.round() as i32);
            let moved = |glyph: PlacedGlyph| PlacedGlyph { x: glyph.x + across, y: glyph.y + down, ..glyph };
            let before = block.glyphs.len();
            block.lines.extend(below.lines.iter().map(|(end, width)| (before + end, width + indent)));
            block.glyphs.extend(below.glyphs.into_iter().map(moved));
            let height = block.height;
            let moved = |(mark, place): (usize, Rect)| {
                (mark, Rect { x: place.x + indent.round(), y: place.y + height.round(), ..place })
            };
            block.marks.extend(below.marks.into_iter().map(moved));
            block.width = block.width.max(below.width + indent);
            block.height += below.height;
        }
        block
    }

    /// A space where a line was broken takes no room; in a field, a space at the end does.
    fn place(&mut self, buffer: &Buffer, wraps: bool) -> TextBlock {
        let mut block = TextBlock {
            glyphs: Vec::new(),
            width: 0.0,
            height: 0.0,
            second: None,
            lines: Vec::new(),
            marks: Vec::new(),
            colors: Vec::new(),
        };
        for (index, run) in buffer.layout_runs().enumerate() {
            if index == 1 && run.line_i == 0 {
                block.second = run.glyphs.first().map(|glyph| glyph.start);
            }
            let (mut moved, mut wide) = (0.0, 0.0_f32);
            let mut marked: Option<(usize, Rect)> = None;
            for glyph in run.glyphs {
                let placed = glyph.physical((moved, run.line_y.round()), 1.0);
                let widening = self.widening(placed.cache_key);
                let own = advance(placed.cache_key, glyph.w);
                let is_space = run.text.get(glyph.start..glyph.end).is_some_and(|text| text.trim().is_empty());
                if !wraps || !is_space {
                    wide = wide.max(glyph.x + moved + own + widening);
                }
                if let Some(mark) = glyph.metadata.checked_sub(1) {
                    let left = glyph.x + moved;
                    if marked.is_some_and(|(before, _)| before != mark) {
                        block.marks.extend(marked.take());
                    }
                    let (_, place) = marked.get_or_insert((mark, Rect::new(left, run.line_top, 0.0, run.line_height)));
                    place.width = left + own + widening - place.x;
                }
                moved += widening;
                block.glyphs.push(PlacedGlyph {
                    key: placed.cache_key,
                    x: placed.x,
                    y: placed.y,
                    mark: glyph.metadata.checked_sub(1),
                });
            }
            block.marks.extend(marked);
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

/// How much room a letter takes. The line says how wide it is in the font, and not where it ends on the pixels.
fn advance(key: CacheKey, width: f32) -> f32 {
    if f32::from_bits(key.font_size_bits) < LEAST_SHARP { width } else { width.round() }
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
