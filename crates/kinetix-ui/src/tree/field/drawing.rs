// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A field on the screen: its letters, what is chosen and the cursor.

use kinetix_render::{Fonts, Marks, Point, Rect, TextStyle};

use super::Field;
use crate::style::Style;
use crate::tree::Interface;
use crate::tree::node::TextBox;
use crate::tree::paint::Canvas;
use crate::tree::update::text_style;

/// The same place can be measured with a fraction more or less, which does not break the lines again.
const NEAR: f32 = 1.5;

impl Field {
    /// How high the text is when it has this width, in interface pixels.
    pub fn height(&mut self, text: &mut TextBox, style: &Style, fonts: &mut Fonts, (width, scale): (f32, f32)) -> f32 {
        let room = width * scale - caret_width(scale);
        self.measure(text, &self.written(style, scale), fonts, room);
        text.block.as_ref().map_or(style.text.line_height, |block| block.height / scale)
    }

    fn written(&self, style: &Style, scale: f32) -> TextStyle {
        TextStyle { wrap: self.has_lines, ellipsis: false, marks: Marks::None, ..text_style(style, scale) }
    }

    fn measure(&mut self, text: &mut TextBox, style: &TextStyle, fonts: &mut Fonts, room: f32) {
        let room = self.has_lines.then_some(room.max(1.0));
        let is_same = match (room, self.room) {
            (Some(room), Some(before)) => (room - before).abs() < NEAR,
            (room, before) => room == before,
        };
        if text.block.is_some() && !self.places.is_empty() && is_same {
            return;
        }
        let (block, places) = fonts.layout_written(&text.text, style, room);
        (text.block, self.places, self.room) = (Some(block), places, room);
    }

    /// The areas of what is chosen, from the corner of the text. A chosen end of a line is a narrow one.
    fn areas(&self, line_height: f32) -> Vec<Rect> {
        let mut areas: Vec<Rect> = Vec::new();
        for letter in self.chosen() {
            let (place, next) = (self.place(letter), self.place(letter + 1));
            let end = if next.y == place.y { next.x } else { place.x + (line_height / 4.0).round() };
            match areas.last_mut().filter(|area| area.y == place.y) {
                Some(area) => area.width = end - area.x,
                None => areas.push(Rect::new(place.x, place.y, end - place.x, line_height)),
            }
        }
        areas
    }
}

fn caret_width(scale: f32) -> f32 {
    scale.round().max(1.0)
}

impl Interface {
    pub(in crate::tree) fn paint_field(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let inside = self.inside(node).to_pixels(self.scale);
        let (is_focused, scale) = (self.focus == Some(node), self.scale);
        let own = &mut self.nodes[node];
        let (Some(field), Some(text)) = (&mut own.field, &mut own.text) else { return };
        let style = field.written(&own.style, scale);
        let line = if field.has_lines { style.line_height } else { inside.height };
        let caret = Rect { width: caret_width(scale), height: line, ..inside };
        field.measure(text, &style, canvas.fonts, inside.width - caret.width);
        let (place, length) = (field.place(field.cursor), field.place(usize::MAX).x);
        // The cursor after a text at the right stands in the space around it, and never moves the text.
        let free = (inside.width - length).max(0.0);
        let seen = first_seen(field.shift, place.x, length, inside.width - caret.width);
        field.shift = match (field.has_lines, is_focused) {
            (true, _) => 0.0,
            (false, true) => seen - (free * own.style.text.align).round(),
            (false, false) => -(free * own.style.text.align).round(),
        };
        canvas.list.push_clip(Rect { width: inside.width + caret.width, ..inside });
        let corner = Point { x: inside.x - field.shift, y: inside.y };
        if is_focused {
            let color = own.style.selection.faded(opacity);
            for area in field.areas(line) {
                canvas.list.solid(Rect { x: corner.x + area.x, y: corner.y + area.y, ..area }, color);
            }
        }
        if field.value.is_empty() && !field.prompt.0.is_empty() {
            let (prompt, block) = &mut field.prompt;
            if block.as_ref().is_none_or(|(made_for, _)| *made_for != scale) {
                *block = Some((scale, canvas.fonts.layout(prompt, &style, None)));
            }
            if let Some((_, block)) = block {
                let free = (inside.width - block.width).max(0.0) * own.style.text.align;
                let at = Point { x: inside.x + free.round(), ..corner };
                canvas.list.text(canvas.fonts, block, at, own.style.prompt.faded(opacity));
            }
        }
        let color = own.style.text.color.faded(opacity);
        if let Some(block) = &text.block {
            canvas.list.text(canvas.fonts, block, corner, color);
        }
        if is_focused && self.caret && !field.is_fixed {
            canvas.list.solid(Rect { x: corner.x + place.x, y: corner.y + place.y, ..caret }, color);
        }
        canvas.list.pop_clip();
    }
}

/// Where a text begins to be seen: the cursor is always in sight, and there is no empty space after a long text.
/// `before` may be below zero, as it has the space before a text that is at the right.
pub(super) fn first_seen(before: f32, cursor: f32, length: f32, room: f32) -> f32 {
    before.min(cursor).max(cursor - room).min((length - room).max(0.0)).max(0.0)
}
