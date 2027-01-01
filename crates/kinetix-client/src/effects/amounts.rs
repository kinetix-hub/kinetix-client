// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Paints the numbers over the map. The sizes are the ones of the official NumericalEffectsTemplate.qml, and do not
//! grow with the map.

use std::collections::HashMap;

use kinetix_core::Position;
use kinetix_render::{Color, Marks, Point, Rect, TextBlock, TextStyle};

use super::Number;
use crate::stage::Over;

/// How far it goes up.
const RISE: f32 = 20.0;
/// Between two numbers of the same tile.
const GAP: f32 = 2.0;
/// There are no more numbers after these pixels.
const WIDEST: f32 = 48.0;
const OUTLINE: Color = Color::rgba(0, 0, 0, 255);
/// Numbers with their letters ready. More than are ever seen at once.
const MOST_WRITTEN: usize = 400;

#[derive(Default)]
pub struct Amounts {
    written: HashMap<u64, TextBlock>,
    /// How much the letters are enlarged.
    scale: f32,
}

impl Amounts {
    /// Paints over the map, which is at `place`. `find` tells where a tile is in it, in pixels of the screen, and how
    /// many of them each pixel of the world has.
    pub fn paint(
        &mut self,
        over: &mut Over<'_>,
        numbers: impl Iterator<Item = Number>,
        place: Rect,
        find: impl Fn(Position) -> Option<(Point, f32)>,
    ) {
        let (families, scale) = over.interface.letters();
        if self.scale != scale || self.written.len() > MOST_WRITTEN {
            self.written.clear();
            self.scale = scale;
        }
        // Where the next one of each tile goes.
        let mut ends: Vec<(Position, f32, f32)> = Vec::new();
        over.list.push_clip(place);
        for number in numbers {
            let Some((corner, zoom)) = find(number.at) else { continue };
            let block = self.written.entry(number.amount).or_insert_with(|| {
                let style = TextStyle {
                    families: families.clone(),
                    size: 11.0 * scale,
                    line_height: (13.0 * scale).round(),
                    weight: 700,
                    wrap: false,
                    ellipsis: false,
                    marks: Marks::None,
                };
                over.fonts.layout(&number.amount.to_string(), &style, None)
            });
            let step = block.width + GAP * scale;
            let x = match ends.iter_mut().find(|(at, ..)| *at == number.at) {
                Some((_, _, wide)) if *wide >= WIDEST * scale => continue,
                Some((_, end, wide)) => {
                    let x = *end;
                    (*end, *wide) = (x + step, *wide + step);
                    x
                }
                None => {
                    let x = corner.x + number.place.0 * zoom - block.width / 2.0;
                    ends.push((number.at, x + step, step));
                    x
                }
            };
            let y = corner.y + number.place.1 * zoom - (number.part * RISE * scale).round();
            // One at the border of the map is seen whole.
            let inside = |at: f32, start: f32, room: f32| at.min(start + room.max(0.0)).max(start).round();
            let at = Point {
                x: inside(x, place.x, place.width - block.width),
                y: inside(y, place.y, place.height - block.height),
            };
            let [red, green, blue] = number.color;
            over.list.outlined_text(over.fonts, block, at, Color::rgba(red, green, blue, 255), OUTLINE);
        }
        over.list.pop_clip();
    }
}
