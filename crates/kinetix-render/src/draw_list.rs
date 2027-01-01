// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use crate::geometry::{Color, Point, Rect, Sector};
use crate::images::{ImageId, Images};
use crate::text::{Fonts, TextBlock};

/// Bytes of one rectangle on the graphics card; the order is the one of `shader.wgsl`.
pub(crate) const INSTANCE_BYTES: usize = 17 * 4;

const SOLID: f32 = 0.0;
const IMAGE: f32 = 1.0;
const LETTER: f32 = 2.0;
/// A letter that is read from below to above.
const TURNED: f32 = 3.0;
/// An image that is made as large as its target.
const STRETCHED: f32 = 4.0;
/// Only the shape of an image, in one color.
const SHAPE: f32 = 5.0;
/// A part of a ring.
const SECTOR: f32 = 6.0;
/// An image without any color.
const GREY: f32 = 7.0;
/// Added to what something is when it only adds its light to what is behind.
const LIGHT: f32 = 10.0;

/// Part of an image, which fills the target.
#[derive(Debug, Clone, Copy)]
pub struct ImageQuad {
    pub image: ImageId,
    /// Part of the image, in its own pixels.
    pub source: Rect,
    /// Where, in screen pixels.
    pub target: Rect,
    /// Screen pixels per image pixel.
    pub scale: f32,
    /// Image pixels skipped at the top left.
    pub shift: Point,
    /// It is made as large as the target instead of repeated. The scale and the shift do not count then.
    pub is_stretched: bool,
    /// Only its shape is seen, in the color of the tint. Not for what is stretched.
    pub is_shape: bool,
    /// It is seen without any color. Not for what is stretched.
    pub is_grey: bool,
    /// Its light is added to what is behind it.
    pub is_light: bool,
    pub tint: Color,
}

/// What a frame shows, from back to front, in screen pixels.
#[derive(Default)]
pub struct DrawList {
    pub(crate) bytes: Vec<u8>,
    clips: Vec<Rect>,
    /// How many of the first rectangles are behind the world.
    pub(crate) behind: usize,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.clips.clear();
        self.behind = 0;
    }

    /// The world goes over what is here already, and behind what comes after.
    pub fn put_world(&mut self) {
        self.behind = self.len();
    }

    pub fn len(&self) -> usize {
        self.bytes.len() / INSTANCE_BYTES
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn push_clip(&mut self, area: Rect) {
        let area = self.clips.last().map_or(area, |outer| outer.intersect(&area));
        self.clips.push(area);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    pub fn solid(&mut self, target: Rect, color: Color) {
        if color.alpha > 0 {
            self.push(target, Rect::default(), Point::default(), color, SOLID, 1.0);
        }
    }

    /// A part of a ring around this point, or only a line of this width inside its border. Its light is added to what
    /// is behind when `is_light`.
    pub fn sector(&mut self, center: Point, sector: Sector, line: Option<f32>, color: Color, is_light: bool) {
        if color.alpha == 0 || sector.is_empty() {
            return;
        }
        let around = sector.bounds();
        let (left, top) = ((center.x + around.x).floor() - 1.0, (center.y + around.y).floor() - 1.0);
        let (right, bottom) = ((center.x + around.right()).ceil() + 1.0, (center.y + around.bottom()).ceil() + 1.0);
        let shape = Rect::new(sector.inner, sector.outer, sector.from.to_radians(), sector.sweep().to_radians());
        let middle = Point { x: center.x - left, y: center.y - top };
        let kind = SECTOR + if is_light { LIGHT } else { 0.0 };
        self.push(Rect::new(left, top, right - left, bottom - top), shape, middle, color, kind, line.unwrap_or(0.0));
    }

    pub fn image(&mut self, images: &Images, quad: ImageQuad) {
        let Some(region) = images.region(quad.image) else {
            return;
        };
        let mut source = quad.source;
        source.x += region.x as f32;
        source.y += region.y as f32;
        if source.is_empty() {
            return;
        }
        let light = if quad.is_light { LIGHT } else { 0.0 };
        if quad.is_stretched {
            let size = Point { x: quad.target.width, y: quad.target.height };
            self.push(quad.target, source, size, quad.tint, STRETCHED + light, 1.0);
        } else {
            let kind = match (quad.is_shape, quad.is_grey) {
                (true, _) => SHAPE,
                (_, true) => GREY,
                _ => IMAGE,
            };
            self.push(quad.target, source, quad.shift, quad.tint, kind + light, quad.scale);
        }
    }

    pub fn text(&mut self, fonts: &mut Fonts, block: &TextBlock, at: Point, color: Color) {
        self.letters(fonts, block, at, |_| color);
    }

    /// A text whose marked parts have this color, or the one that each of them says.
    pub fn marked_text(&mut self, fonts: &mut Fonts, block: &TextBlock, at: Point, color: Color, marked: Color) {
        let fade = f32::from(color.alpha) / f32::from(u8::MAX);
        self.letters(fonts, block, at, |mark| match mark {
            None => color,
            Some(mark) => block.colors.get(mark).map_or(marked, |own| own.faded(fade)),
        });
    }

    fn letters(&mut self, fonts: &mut Fonts, block: &TextBlock, at: Point, color: impl Fn(Option<usize>) -> Color) {
        for glyph in &block.glyphs {
            let Some(slot) = fonts.glyph(glyph.key) else {
                continue;
            };
            let target = Rect {
                x: at.x.round() + (glyph.x + slot.left) as f32,
                y: at.y.round() + (glyph.y - slot.top) as f32,
                width: slot.width as f32,
                height: slot.height as f32,
            };
            let source = Rect { x: slot.x as f32, y: slot.y as f32, width: target.width, height: target.height };
            self.push(target, source, Point::default(), color(glyph.mark), LETTER, 1.0);
        }
    }

    /// A text of one line that is read from below to above, in a place as wide as the line is high.
    pub fn turned_text(&mut self, fonts: &mut Fonts, block: &TextBlock, at: Point, color: Color) {
        let length = block.width.round() as i32;
        for glyph in &block.glyphs {
            let Some(slot) = fonts.glyph(glyph.key) else {
                continue;
            };
            let (width, height) = (slot.width as f32, slot.height as f32);
            let along = glyph.x + slot.left + slot.width as i32;
            let target = Rect {
                x: at.x.round() + (glyph.y - slot.top) as f32,
                y: at.y.round() + (length - along) as f32,
                width: height,
                height: width,
            };
            let source = Rect { x: slot.x as f32, y: slot.y as f32, width, height };
            self.push(target, source, Point::default(), color, TURNED, 1.0);
        }
    }

    /// A text with a border of one pixel, to be read over anything.
    pub fn outlined_text(&mut self, fonts: &mut Fonts, block: &TextBlock, at: Point, color: Color, outline: Color) {
        self.outlined_marked_text(fonts, block, at, [color, color], outline);
    }

    /// The second color is the one of the marked parts.
    pub fn outlined_marked_text(
        &mut self,
        fonts: &mut Fonts,
        block: &TextBlock,
        at: Point,
        [color, marked]: [Color; 2],
        outline: Color,
    ) {
        if outline.alpha > 0 {
            for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                self.text(fonts, block, Point { x: at.x + x, y: at.y + y }, outline);
            }
        }
        self.marked_text(fonts, block, at, color, marked);
    }

    fn push(&mut self, target: Rect, source: Rect, shift: Point, color: Color, kind: f32, scale: f32) {
        let clip = self.clips.last().copied().unwrap_or(Rect::new(0.0, 0.0, 1e6, 1e6));
        if target.intersect(&clip).is_empty() {
            return;
        }
        let floats = [
            [target.x, target.y, target.width, target.height],
            [source.x, source.y, source.width, source.height],
            [clip.x, clip.y, clip.right(), clip.bottom()],
            [shift.x, shift.y, kind, scale],
        ];
        for value in floats.as_flattened() {
            self.bytes.extend_from_slice(&value.to_ne_bytes());
        }
        self.bytes.extend_from_slice(&color.bytes());
    }
}
