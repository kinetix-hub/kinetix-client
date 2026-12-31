// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Draws letters without smoothing, as the official client does: the font itself says how to fit each letter to the
//! pixels, and a pixel is either full or empty.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlinePen, Target};
use skrifa::raw::TableProvider as _;
use skrifa::raw::tables::glyf::{Anchor, CompositeGlyphFlags, Glyph};
use skrifa::{FontRef, GlyphId, MetadataProvider as _};

/// Parts a curve is cut into. Letters without smoothing are small, so this is far more than needed.
const PARTS: u32 = 64;
/// The largest side of a letter. A broken font could ask for one without end.
const MOST_SIDE: f32 = 512.0;
/// How deep a letter can be made of other letters.
const MOST_DEPTH: u32 = 4;

pub(crate) struct Letter {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// Full or empty, from 0 to 255, line by line from the top.
    pub pixels: Vec<u8>,
}

/// How the letters of a font fit the pixels at one size.
pub(crate) struct Fitting(HintingInstance);

impl Fitting {
    pub fn new(font: &[u8], index: u32, size: f32) -> Option<Self> {
        let outlines = FontRef::from_index(font, index).ok()?.outline_glyphs();
        let options = HintingOptions { target: Target::Mono, ..Default::default() };
        HintingInstance::new(&outlines, Size::new(size), LocationRef::default(), options).ok().map(Self)
    }

    /// How much the space a letter takes changes when it is fitted to the pixels.
    pub fn widening(&self, font: &[u8], index: u32, letter: u16) -> f32 {
        let difference = || {
            let font = FontRef::from_index(font, index).ok()?;
            let letter = GlyphId::from(letter);
            let settings = DrawSettings::hinted(&self.0, false);
            let fitted = font.outline_glyphs().get(letter)?.draw(settings, &mut Path::default()).ok()?.advance_width?;
            let plain = font.glyph_metrics(self.0.size(), LocationRef::default()).advance_width(letter)?;
            Some(fitted.round() - plain.round())
        };
        difference().unwrap_or(0.0)
    }

    /// `None` for letters without a drawing, such as the space.
    pub fn draw(&self, font: &[u8], index: u32, letter: u16) -> Option<Letter> {
        let font = FontRef::from_index(font, index).ok()?;
        let letter = GlyphId::from(letter);
        let outline = font.outline_glyphs().get(letter)?;
        let mut path = Path { moves: self.snaps(&font, letter).unwrap_or_default().into_iter(), ..Default::default() };
        outline.draw(DrawSettings::hinted(&self.0, false), &mut path).ok()?;
        path.close();
        path.fill()
    }
}

impl Fitting {
    /// Accented letters are two drawings joined, and the font asks for the accent on a whole pixel. The library only
    /// does it for the height. This is how far each contour still has to go sideways.
    fn snaps(&self, font: &FontRef, letter: GlyphId) -> Option<Vec<f32>> {
        let (loca, glyf) = (font.loca(None).ok()?, font.glyf().ok()?);
        let Glyph::Composite(joined) = loca.get_glyf(letter, &glyf).ok()?? else { return None };
        let scale = self.0.size().linear_scale(font.head().ok()?.units_per_em());
        let mut snaps = Vec::new();
        for part in joined.components() {
            let place = match part.anchor {
                Anchor::Offset { x, .. } if part.flags.contains(CompositeGlyphFlags::ROUND_XY_TO_GRID) => {
                    f32::from(x) * scale
                }
                _ => 0.0,
            };
            let contours = contours(font, part.glyph.into(), MOST_DEPTH)?;
            snaps.extend(std::iter::repeat_n((place + 0.5).floor() - place, contours));
        }
        Some(snaps)
    }
}

fn contours(font: &FontRef, letter: GlyphId, depth: u32) -> Option<usize> {
    let (loca, glyf) = (font.loca(None).ok()?, font.glyf().ok()?);
    match loca.get_glyf(letter, &glyf).ok()? {
        None => Some(0),
        Some(Glyph::Simple(simple)) => usize::try_from(simple.number_of_contours()).ok(),
        Some(Glyph::Composite(joined)) => {
            let depth = depth.checked_sub(1)?;
            joined.components().map(|part| contours(font, part.glyph.into(), depth)).sum()
        }
    }
}

/// The outline as straight lines, in pixels, with y growing up.
#[derive(Default)]
struct Path {
    lines: Vec<[(f32, f32); 2]>,
    start: (f32, f32),
    at: (f32, f32),
    /// How far each of the next contours goes sideways, and the one being drawn.
    moves: std::vec::IntoIter<f32>,
    moved: f32,
}

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.moved = self.moves.next().unwrap_or(0.0);
        self.start = (x + self.moved, y);
        self.at = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.go(x + self.moved, y);
    }

    fn quad_to(&mut self, middle_x: f32, middle_y: f32, x: f32, y: f32) {
        let from = (self.at.0 - self.moved, self.at.1);
        for part in 1..=PARTS {
            let t = part as f32 / PARTS as f32;
            let mix = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
            self.line_to(mix(from.0, middle_x, x), mix(from.1, middle_y, y));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let from = (self.at.0 - self.moved, self.at.1);
        for part in 1..=PARTS {
            let t = part as f32 / PARTS as f32;
            let s = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
            };
            self.line_to(mix(from.0, x1, x2, x), mix(from.1, y1, y2, y));
        }
    }

    fn close(&mut self) {
        if self.at != self.start {
            self.go(self.start.0, self.start.1);
        }
    }
}

impl Path {
    fn go(&mut self, x: f32, y: f32) {
        self.lines.push([self.at, (x, y)]);
        self.at = (x, y);
    }

    fn fill(&self) -> Option<Letter> {
        let points = || self.lines.iter().flatten();
        let least = points().fold((f32::MAX, f32::MAX), |least, at| (least.0.min(at.0), least.1.min(at.1)));
        let most = points().fold((f32::MIN, f32::MIN), |most, at| (most.0.max(at.0), most.1.max(at.1)));
        let (left, bottom) = (least.0.floor(), least.1.floor());
        let (width, height) = (most.0.ceil() - left, most.1.ceil() - bottom);
        // Written so that a number that is not one is refused too.
        if !(width >= 1.0 && height >= 1.0 && width <= MOST_SIDE && height <= MOST_SIDE) {
            return None;
        }
        let mut grid = Grid { width: width as usize, height: height as usize, full: Vec::new() };
        grid.full = vec![false; grid.width * grid.height];
        let moved = |(x, y): (f32, f32)| (x - left, y - bottom);
        let across: Vec<_> = self.lines.iter().map(|line| line.map(moved)).collect();
        let along: Vec<_> = across.iter().map(|line| line.map(|(x, y)| (y, x))).collect();

        // A pixel is full when its middle is inside.
        let mut thin = Vec::new();
        for row in 0..grid.height {
            for span in spans(&across, row as f32 + 0.5) {
                let (first, after) = middles(span);
                (first..after).for_each(|column| grid.set(column, row));
                if first >= after && goes_on(&across, row, span) {
                    thin.push((((span.0 + span.1) / 2.0) as usize, row, true));
                }
            }
        }
        // Strokes thinner than a pixel can pass between two middles. They get the nearest pixel, or the letter would
        // have holes.
        for column in 0..grid.width {
            for span in spans(&along, column as f32 + 0.5) {
                let (first, after) = middles(span);
                if first >= after && goes_on(&along, column, span) {
                    thin.push((column, ((span.0 + span.1) / 2.0) as usize, false));
                }
            }
        }
        for (column, row, sideways) in thin {
            let neighbours = if sideways {
                [(column.wrapping_sub(1), row), (column + 1, row)]
            } else {
                [(column, row.wrapping_sub(1)), (column, row + 1)]
            };
            if !neighbours.iter().any(|&(column, row)| grid.is_full(column, row)) {
                grid.set(column, row);
            }
        }
        let pixels = grid.full.chunks(grid.width).rev().flatten().map(|&full| if full { 255 } else { 0 }).collect();
        Some(Letter {
            left: left as i32,
            top: (bottom + height) as i32,
            width: width as u32,
            height: height as u32,
            pixels,
        })
    }
}

struct Grid {
    width: usize,
    height: usize,
    full: Vec<bool>,
}

impl Grid {
    fn place(&self, column: usize, row: usize) -> Option<usize> {
        (column < self.width && row < self.height).then(|| row * self.width + column)
    }

    fn is_full(&self, column: usize, row: usize) -> bool {
        self.place(column, row).and_then(|place| self.full.get(place)).is_some_and(|&full| full)
    }

    fn set(&mut self, column: usize, row: usize) {
        if let Some(full) = self.place(column, row).and_then(|place| self.full.get_mut(place)) {
            *full = true;
        }
    }
}

/// The pixels whose middle is inside a part of a line: the first one, and the one after the last.
fn middles((from, to): (f32, f32)) -> (usize, usize) {
    ((from - 0.5).ceil().max(0.0) as usize, ((to - 0.5).floor() + 1.0).max(0.0) as usize)
}

/// Whether a thin part is in the middle of a stroke. Its tips are left empty, as Windows does.
fn goes_on(lines: &[[(f32, f32); 2]], line: usize, (from, to): (f32, f32)) -> bool {
    [-0.5, 1.5].iter().all(|&next| {
        let reach = |&(start, end): &(f32, f32)| start <= to + 1.0 && end >= from - 1.0;
        spans(lines, line as f32 + next).iter().any(reach)
    })
}

/// The parts of a horizontal line that are inside the outline.
fn spans(lines: &[[(f32, f32); 2]], height: f32) -> Vec<(f32, f32)> {
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for &[from, to] in lines {
        let turn = match (from.1 <= height, to.1 <= height) {
            (true, false) => 1,
            (false, true) => -1,
            _ => continue,
        };
        crossings.push((from.0 + (height - from.1) / (to.1 - from.1) * (to.0 - from.0), turn));
    }
    crossings.sort_unstable_by(|left, right| left.0.total_cmp(&right.0));
    let mut inside = 0;
    let mut start = 0.0;
    let mut spans = Vec::new();
    for (at, turn) in crossings {
        if inside == 0 {
            start = at;
        }
        inside += turn;
        if inside == 0 {
            spans.push((start, at));
        }
    }
    spans
}
