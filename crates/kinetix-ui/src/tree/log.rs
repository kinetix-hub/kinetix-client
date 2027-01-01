// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A long text that grows at its end, such as a chat. It is one element however many lines it has, and only the ones in
//! sight keep their letters.

use std::collections::VecDeque;
use std::ops::Range;

use kinetix_render::{Color, Colored, Fonts, Point, TextBlock, TextStyle};

use super::Interface;
use super::paint::Canvas;
use super::update::text_style;
use crate::style::{Token, Variables, read_tokens};
use crate::value::Value;

/// How much the lines of a broken text are moved to the right, in interface pixels.
const INDENT: f32 = 10.0;

struct Line {
    number: f64,
    /// As it is in the list.
    told: String,
    text: String,
    /// Words that can be pressed, in bytes of the text.
    links: Vec<Range<usize>>,
    /// Words that only have a color of their own.
    words: Colored,
    /// The one of the element when the line does not say.
    color: Option<Color>,
    /// In screen pixels, once it was measured.
    height: Option<f32>,
    block: Option<TextBlock>,
}

impl Line {
    fn layout(&self, style: &TextStyle, width: f32, indent: f32, fonts: &mut Fonts) -> TextBlock {
        let places = if self.links.is_empty() { &self.words.places } else { &self.links };
        fonts.layout_hanging(&self.text, places, style, width, indent).colored(&self.words.colors)
    }
}

#[derive(Default)]
pub struct Log {
    pub path: String,
    lines: VecDeque<Line>,
    /// What the lines were measured for: their width and look.
    made_for: Option<(f32, TextStyle)>,
    /// Of all the lines, in screen pixels.
    height: f32,
    /// Of those that went away at the start and were not taken from the scroll yet.
    gone: f32,
    /// Something else is shown now, from its end.
    is_new: bool,
}

impl Log {
    /// Follows the list, which only loses lines at its start and gains them at its end, or is another one.
    fn follow(&mut self, list: &[Value], variables: &Variables) {
        let first = list.first().map(number);
        while self.lines.front().is_some_and(|line| Some(line.number) != first) {
            self.gone += self.lines.pop_front().and_then(|line| line.height).unwrap_or_default();
        }
        let same = |(line, value): (&Line, &Value)| line.number == number(value) && line.told == text(value, "text");
        if self.lines.len() > list.len() || !self.lines.iter().zip(list).all(same) {
            self.lines.clear();
        }
        self.is_new |= self.lines.is_empty();
        for value in list.iter().skip(self.lines.len()) {
            let color = read_tokens(&text(value, "color"), variables).ok();
            let color = color.and_then(|tokens| match *tokens.as_slice() {
                [Token::Color(color)] => Some(color),
                _ => None,
            });
            let told = text(value, "text");
            let is = |name: &str| part(value, name).is_some_and(Value::is_true);
            let (text, links) = if is("links") { apart(&told) } else { (told.clone(), Vec::new()) };
            let mut words = if is("colored") { Colored::read(&told) } else { Colored::default() };
            let text = if is("colored") { std::mem::take(&mut words.text) } else { text };
            let number = number(value);
            self.lines.push_back(Line { number, told, text, links, words, color, height: None, block: None });
        }
    }

    pub fn forget(&mut self) {
        self.made_for = None;
    }

    fn measure(&mut self, width: f32, style: &TextStyle, indent: f32, fonts: &mut Fonts) {
        let is_same = self.made_for.as_ref().is_some_and(|(made, look)| *made == width && look == style);
        if !is_same {
            self.lines.iter_mut().for_each(|line| (line.height, line.block) = (None, None));
            self.made_for = Some((width, style.clone()));
        }
        for line in self.lines.iter_mut().filter(|line| line.height.is_none()) {
            let block = line.layout(style, width, indent, fonts);
            line.height = Some(block.height.max(style.line_height));
            line.block = Some(block);
        }
        self.height = self.lines.iter().filter_map(|line| line.height).sum();
    }
}

/// The text without the marks around its words, and where these are: `{trade}` is `trade`.
fn apart(told: &str) -> (String, Vec<Range<usize>>) {
    let (mut text, mut links, mut rest) = (String::with_capacity(told.len()), Vec::new(), told);
    while let Some((before, word, after)) =
        rest.split_once('{').and_then(|(before, rest)| rest.split_once('}').map(|(word, after)| (before, word, after)))
    {
        text.push_str(before);
        let start = text.len();
        text.push_str(word);
        links.push(start..text.len());
        rest = after;
    }
    text.push_str(rest);
    (text, links)
}

fn part<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Map(parts) => parts.get(name),
        _ => None,
    }
}

fn number(value: &Value) -> f64 {
    part(value, "number").and_then(Value::number).unwrap_or_default()
}

fn text(value: &Value, name: &str) -> String {
    part(value, name).map(ToString::to_string).unwrap_or_default()
}

impl Interface {
    /// Reads again the lists that a change can have reached.
    pub(super) fn follow_logs(&mut self, changed: impl Fn(&str) -> bool) {
        let store = self.store.clone();
        let store = store.borrow();
        let nodes: Vec<_> = self.nodes.alive().collect();
        for node in nodes {
            let Some(log) = self.nodes[node].log.as_mut().filter(|log| changed(&log.path)) else { continue };
            let list = match store.get(&log.path) {
                Some(Value::List(list)) => list.as_slice(),
                _ => &[],
            };
            log.follow(list, &self.library.sheet.variables);
            self.logs_changed = true;
        }
    }

    /// Measures what is new. Who was reading the end stays there, and who was not keeps seeing the same lines.
    pub(super) fn place_logs(&mut self, fonts: &mut Fonts) {
        self.logs_changed = false;
        let nodes: Vec<_> = self.nodes.alive().filter(|&node| self.nodes[node].log.is_some()).collect();
        for node in nodes {
            let (inside, scale) = (self.inside(node), self.scale);
            let own = &mut self.nodes[node];
            let style = text_style(&own.style, scale);
            let Some(log) = &mut own.log else { continue };
            let width = ((inside.width - own.style.layout.scrollbar_width) * scale).floor();
            if width < 1.0 {
                continue;
            }
            let was_at_end = own.scroll >= own.scroll_range - 1.0 || std::mem::take(&mut log.is_new);
            log.measure(width, &style, INDENT * scale, fonts);
            let gone = std::mem::take(&mut log.gone);
            own.scroll_range = (log.height / scale - inside.height).max(0.0);
            own.scroll = if was_at_end { own.scroll_range } else { own.scroll - gone / scale };
            own.scroll = own.scroll.clamp(0.0, own.scroll_range);
        }
    }

    /// The word that can be pressed at this point of the screen, in interface pixels.
    pub(super) fn link_at(&self, node: usize, at: Point) -> Option<&str> {
        let own = &self.nodes[node];
        let log = own.log.as_ref()?;
        let view = self.inside(node).to_pixels(self.scale);
        if !view.contains(Point { x: at.x * self.scale, y: at.y * self.scale }) {
            return None;
        }
        let mut place = Point { x: at.x * self.scale - view.x, y: at.y * self.scale - self.first_line(node)? };
        for line in &log.lines {
            let height = line.height.unwrap_or_default();
            if place.y < height {
                let link = line.block.as_ref()?.mark_at(place)?;
                return line.text.get(line.links.get(link)?.clone());
            }
            place.y -= height;
        }
        None
    }

    /// Where the lines begin, in screen pixels. A few of them stay at the bottom, near where the player writes.
    fn first_line(&self, node: usize) -> Option<f32> {
        let own = &self.nodes[node];
        let view = self.inside(node).to_pixels(self.scale);
        let free = (view.height - own.log.as_ref()?.height).max(0.0);
        Some(view.y + free - (own.scroll * self.scale).round())
    }

    pub(super) fn paint_log(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let (inside, scale) = (self.inside(node), self.scale);
        let Some(mut y) = self.first_line(node) else { return };
        let own = &mut self.nodes[node];
        let (color, outline) = (own.style.text.color, own.style.text.outline);
        let link = Some(own.style.text.mark).filter(|mark| mark.alpha > 0);
        let view = inside.to_pixels(scale);
        let Some(log) = &mut own.log else { return };
        let Some((width, style)) = &log.made_for else { return };
        canvas.list.push_clip(view);
        for line in &mut log.lines {
            let height = line.height.unwrap_or_default();
            if y + height > view.y && y < view.bottom() {
                if line.block.is_none() {
                    line.block = Some(line.layout(style, *width, INDENT * scale, canvas.fonts));
                }
                let Some(block) = &line.block else { continue };
                let color = line.color.unwrap_or(color);
                let colors = [color, link.unwrap_or(color)].map(|color| color.faded(opacity));
                let at = Point { x: view.x, y };
                canvas.list.outlined_marked_text(canvas.fonts, block, at, colors, outline.faded(opacity));
            } else {
                line.block = None;
            }
            y += height;
        }
        canvas.list.pop_clip();
    }
}

#[cfg(test)]
mod tests;
