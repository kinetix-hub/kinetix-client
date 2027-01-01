// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use kinetix_render::{Color, DrawList, Fonts, ImageId, ImageQuad, Images, Point, Rect};

use super::Interface;
use super::thing::{NoThings, Things};
use super::update::{SCROLLBAR, text_style};

/// What drawing needs, all in screen pixels.
pub struct Canvas<'a> {
    pub list: &'a mut DrawList,
    pub images: &'a mut Images,
    pub fonts: &'a mut Fonts,
    pub things: &'a mut dyn Things,
}

/// The two ends of the handle, which are never repeated.
const HANDLE_END: f32 = 6.0;
/// Two buttons and the shortest handle, as in the official `TibiaScrollBar.qml`.
const SHORTEST_BAR: f32 = 2.0 * SCROLLBAR + 14.0;

impl Interface {
    pub fn paint(&mut self, list: &mut DrawList, images: &mut Images, fonts: &mut Fonts, things: &mut dyn Things) {
        self.behind = false;
        let mut canvas = Canvas { list, images, fonts, things };
        self.paint_node(&mut canvas, self.root, 1.0);
        for overlay in self.overlays.clone() {
            if self.is_inspector(overlay) {
                self.paint_chosen(&mut canvas);
            }
            self.paint_node(&mut canvas, overlay, 1.0);
        }
    }

    /// What the world covers. It comes first; then the world, and then the rest.
    pub fn paint_behind(&mut self, list: &mut DrawList, images: &mut Images, fonts: &mut Fonts) {
        self.behind = true;
        let mut canvas = Canvas { list, images, fonts, things: &mut NoThings };
        let nodes: Vec<_> = self.nodes.alive().filter(|&node| self.nodes[node].behind).collect();
        for node in nodes {
            // Its area is not shown before a character enters.
            if !self.nodes[node].rect.is_empty() {
                self.paint_node(&mut canvas, node, 1.0);
            }
        }
    }

    fn paint_node(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let own = &self.nodes[node];
        let opacity = opacity * own.style.opacity;
        if own.hidden || opacity <= 0.0 || (own.behind && !self.behind) {
            return;
        }
        canvas.list.push_clip(own.clip.to_pixels(self.scale));
        let target = own.rect.to_pixels(self.scale);
        if !target.is_empty() {
            self.paint_box(canvas, node, target, opacity);
            self.paint_thing(canvas, node, opacity);
            self.paint_plot(canvas, node, target, opacity);
            self.paint_text(canvas, node, opacity);
        }
        canvas.list.pop_clip();
        for child in self.nodes[node].children.clone() {
            if self.nodes[child].style.z_index <= 0 {
                self.paint_node(canvas, child, opacity);
            }
        }
        if self.nodes[node].scroll_range > 0.0 || self.nodes[node].style.always_scrolls {
            canvas.list.push_clip(self.nodes[node].clip.to_pixels(self.scale));
            self.paint_scrollbar(canvas, node, opacity);
            canvas.list.pop_clip();
        }
    }

    /// The image, or nothing when it cannot be read; the reason is kept for whoever is editing the files.
    fn image(&mut self, canvas: &mut Canvas<'_>, name: &Arc<str>) -> Option<(ImageId, f32, f32)> {
        if self.missing.contains(name) {
            return None;
        }
        match canvas.images.load(name) {
            Ok(id) => {
                let (width, height) = canvas.images.size(id);
                Some((id, width as f32, height as f32))
            }
            Err(error) => {
                self.missing.insert(name.clone());
                self.report(error.to_string());
                None
            }
        }
    }

    fn paint_box(&mut self, canvas: &mut Canvas<'_>, node: usize, target: Rect, opacity: f32) {
        let style = self.nodes[node].style.clone();
        let tint = Color::WHITE.faded(opacity);
        if self.nodes[node].shaped {
            return self.paint_sector(canvas, node, opacity);
        }
        canvas.list.solid(target, style.background.faded(opacity));
        let own = &self.nodes[node];
        // In the pixels of the image, which may be seen larger than it is.
        let larger = style.background_scale;
        let cell = (own.cell, (own.rect.width / larger).max(1.0), (own.rect.height / larger).max(1.0));
        let scale = self.scale * larger;
        let picture = style.background_image.as_ref().filter(|_| cell.0 != Some(None));
        if let Some((image, width, height)) = picture.and_then(|name| self.image(canvas, name)) {
            let (x, y) = match cell {
                (Some(Some(number)), wide, high) => place_of(number, width, (wide, high)),
                _ => style.background_position,
            };
            let mut quad = ImageQuad {
                image,
                source: Rect::new(0.0, 0.0, width, height),
                target,
                scale,
                shift: Point { x: -x, y: -y },
                is_stretched: false,
                is_shape: false,
                is_grey: style.is_grey,
                is_light: style.is_light,
                tint: style.background_tint.faded(opacity),
            };
            if !style.background_repeat || cell.0.is_some() {
                // The image starts at the position, which is negative to show a later part of it.
                quad.shift = Point::default();
                quad.source = Rect::new(
                    (-x).max(0.0),
                    (-y).max(0.0),
                    (width - (-x).max(0.0)).max(0.0),
                    (height - (-y).max(0.0)).max(0.0),
                );
                let whole = Rect::new(
                    target.x + (x.max(0.0) * scale).round(),
                    target.y + (y.max(0.0) * scale).round(),
                    (quad.source.width * scale).round(),
                    (quad.source.height * scale).round(),
                );
                quad.target = whole.intersect(&target);
            }
            canvas.list.image(canvas.images, quad);
        }
        if let Some((image, width, height)) = style.border_image.as_ref().and_then(|name| self.image(canvas, name)) {
            paint_frame(
                canvas,
                image,
                (width, height),
                (style.border_slice, style.border_stretch),
                target,
                self.scale,
                tint,
            );
        }
        if style.border_color.alpha > 0
            && let Ok(layout) = self.placer.layout(self.nodes[node].place)
        {
            let side = |width: f32| (width * self.scale).round();
            let (top, right) = (side(layout.border.top), side(layout.border.right));
            let (bottom, left) = (side(layout.border.bottom), side(layout.border.left));
            let color = style.border_color.faded(opacity);
            let middle = target.height - top - bottom;
            canvas.list.solid(Rect::new(target.x, target.y, target.width, top), color);
            canvas.list.solid(Rect::new(target.x, target.bottom() - bottom, target.width, bottom), color);
            canvas.list.solid(Rect::new(target.x, target.y + top, left, middle), color);
            canvas.list.solid(Rect::new(target.right() - right, target.y + top, right, middle), color);
        }
    }

    fn paint_text(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        if self.nodes[node].field.is_some() {
            return self.paint_field(canvas, node, opacity);
        }
        if self.nodes[node].log.is_some() {
            return self.paint_log(canvas, node, opacity);
        }
        let scale = self.scale;
        let Ok(layout) = self.placer.layout(self.nodes[node].place).copied() else {
            return;
        };
        let own = &mut self.nodes[node];
        let Some(text) = &mut own.text else { return };
        if text.text.is_empty() {
            return;
        }
        let left = layout.border.left + layout.padding.left;
        if own.style.text.is_turned {
            let block =
                text.block.get_or_insert_with(|| canvas.fonts.layout(&text.text, &text_style(&own.style, scale), None));
            let at = Point {
                x: (own.rect.x + left) * scale,
                y: (own.rect.y + layout.border.top + layout.padding.top) * scale,
            };
            canvas.list.turned_text(canvas.fonts, block, at, own.style.text.color.faded(opacity));
            return;
        }
        let inside = own.rect.width - left - layout.border.right - layout.padding.right;
        // Half a pixel less than needed comes from rounding, and must not break the line.
        let fits = text.natural.is_some_and(|natural| natural.width * scale <= inside * scale + 0.5);
        let limit = (!fits).then(|| text.break_at(inside * scale));
        if text.block.is_none() || text.limit != limit {
            let block = canvas.fonts.layout(&text.text, &text_style(&own.style, scale), limit);
            text.block = Some(block.aligned(own.style.text.align));
            text.limit = limit;
        }
        if let Some(block) = &text.block {
            let free = (inside * scale - block.width).max(0.0);
            let at = Point {
                x: (own.rect.x + left) * scale + free * own.style.text.align,
                y: (own.rect.y + layout.border.top + layout.padding.top) * scale,
            };
            let (color, outline) = (own.style.text.color.faded(opacity), own.style.text.outline.faded(opacity));
            let mark = Some(own.style.text.mark).filter(|mark| mark.alpha > 0);
            let colors = [color, mark.map_or(color, |mark| mark.faded(opacity))];
            canvas.list.outlined_marked_text(canvas.fonts, block, at, colors, outline);
        }
    }

    fn paint_scrollbar(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let Some(names) = self.nodes[node].style.scrollbar.clone() else {
            return;
        };
        let bar = self.scrollbar(node);
        let track = Rect::new(bar.x, bar.y + SCROLLBAR, bar.width, bar.height - 2.0 * SCROLLBAR);
        let up = Rect { height: SCROLLBAR, ..bar };
        let down = Rect { y: bar.bottom() - SCROLLBAR, ..up };
        let handle = self.scrollbar_handle(node);
        let [track_name, handle_name, up_name, down_name, up_pressed, down_pressed] = &names;
        let up_name = if self.presses(node, up) { up_pressed } else { up_name };
        let down_name = if self.presses(node, down) { down_pressed } else { down_name };
        let tint = Color::WHITE.faded(opacity);
        for (name, place) in [(track_name, track), (up_name, up), (down_name, down)] {
            let Some((image, width, height)) = self.image(canvas, name) else {
                continue;
            };
            let quad = ImageQuad {
                image,
                source: Rect::new(0.0, 0.0, width, height),
                target: place.to_pixels(self.scale),
                scale: self.scale,
                shift: Point::default(),
                is_stretched: false,
                is_shape: false,
                is_grey: false,
                is_light: false,
                tint,
            };
            canvas.list.image(canvas.images, quad);
        }
        if let Some((image, width, height)) = self.image(canvas, handle_name) {
            let ends = [HANDLE_END, 0.0, HANDLE_END, 0.0];
            paint_frame(canvas, image, (width, height), (ends, false), handle.to_pixels(self.scale), self.scale, tint);
        }
    }

    pub(super) fn scrollbar(&self, node: usize) -> Rect {
        let rect = self.nodes[node].rect;
        let border = self.placer.layout(self.nodes[node].place).map(|layout| layout.border).unwrap_or_default();
        Rect::new(
            rect.right() - border.right - SCROLLBAR,
            rect.y + border.top,
            SCROLLBAR,
            rect.height - border.top - border.bottom,
        )
    }

    pub(super) fn scrollbar_handle(&self, node: usize) -> Rect {
        let bar = self.scrollbar(node);
        let own = &self.nodes[node];
        let track = (bar.height - 2.0 * SCROLLBAR).max(0.0);
        let seen = bar.height / (bar.height + own.scroll_range).max(1.0);
        let length = (track * seen.max(SHORTEST_BAR / bar.height.max(1.0))).floor().min(track);
        let share = if own.scroll_range > 0.0 { own.scroll / own.scroll_range } else { 0.0 };
        Rect::new(bar.x, bar.y + SCROLLBAR + ((track - length) * share).round(), SCROLLBAR, length)
    }
}

/// Where an image with lines of squares has to begin for this one of them to be seen.
fn place_of(number: u32, width: f32, (wide, high): (f32, f32)) -> (f32, f32) {
    let in_line = ((width / wide).floor() as u32).max(1);
    (-((number % in_line) as f32) * wide, -((number / in_line) as f32) * high)
}

/// Corners as they are; sides and middle repeated.
fn paint_frame(
    canvas: &mut Canvas<'_>,
    image: ImageId,
    (width, height): (f32, f32),
    ([top, right, bottom, left], is_stretched): ([f32; 4], bool),
    target: Rect,
    scale: f32,
    tint: Color,
) {
    let pixels = |size: f32| (size * scale).round();
    let columns = [
        (0.0, left, target.x, pixels(left)),
        (left, width - left - right, target.x + pixels(left), target.width - pixels(left) - pixels(right)),
        (width - right, right, target.right() - pixels(right), pixels(right)),
    ];
    let rows = [
        (0.0, top, target.y, pixels(top)),
        (top, height - top - bottom, target.y + pixels(top), target.height - pixels(top) - pixels(bottom)),
        (height - bottom, bottom, target.bottom() - pixels(bottom), pixels(bottom)),
    ];
    for (source_y, source_height, y, height) in rows {
        for (source_x, source_width, x, width) in columns {
            let quad = ImageQuad {
                image,
                source: Rect::new(source_x, source_y, source_width, source_height),
                target: Rect::new(x, y, width, height),
                scale,
                shift: Point::default(),
                is_stretched,
                is_shape: false,
                is_grey: false,
                is_light: false,
                tint,
            };
            canvas.list.image(canvas.images, quad);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::place_of;

    #[test]
    fn a_square_of_an_image_is_found_by_its_number() {
        assert_eq!(place_of(0, 512.0, (32.0, 32.0)), (0.0, 0.0));
        assert_eq!(place_of(17, 512.0, (32.0, 32.0)), (-32.0, -32.0));
        // An image smaller than the element has one in each line.
        assert_eq!(place_of(2, 10.0, (20.0, 20.0)), (0.0, -40.0));
    }
}
