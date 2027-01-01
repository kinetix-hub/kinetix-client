// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Typing: the element that receives the keys, its cursor, and the window in front.

use kinetix_render::{Fonts, Point, Rect, TextBlock, TextStyle};

use super::node::{Limits, TextBox};
use super::paint::Canvas;
use super::update::text_style;
use super::{Event, Interface};
use crate::style::State;
use crate::value::Value;

/// What is shown in place of each letter of a password.
const HIDDEN: char = '\u{25cf}';
pub(super) const MOST_LETTERS: usize = 255;

/// Keys that do something other than write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    Tab,
    Enter,
    Escape,
}

/// Who the keys are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyboard {
    Game,
    /// Letters go to the main field, and what moves the character goes to the game.
    Shared,
    Interface,
}

/// What an `input` has besides its text. Places are counted in letters.
#[derive(Default)]
pub struct Field {
    pub path: String,
    pub value: String,
    pub secret: bool,
    pub most: usize,
    /// Only for a number: what it can be.
    pub limits: Option<Limits>,
    /// What is shown while it is empty, and its letters at one scale.
    pub prompt: (String, Option<(f32, TextBlock)>),
    /// Has the keyboard whenever nothing else does, as the one of the chat.
    pub is_main: bool,
    pub cursor: usize,
    /// The other end of what is chosen; the same as the cursor when nothing is.
    pub anchor: usize,
    /// How much of the text passed to the left, in screen pixels.
    pub shift: f32,
    /// Where each letter begins, and where the last one ends, in screen pixels. Empty until it is painted.
    pub stops: Vec<f32>,
}

impl Field {
    fn len(&self) -> usize {
        self.value.chars().count()
    }

    fn chosen(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    fn go(&mut self, cursor: usize, choosing: bool) {
        self.cursor = cursor.min(self.len());
        if !choosing {
            self.anchor = self.cursor;
        }
    }

    /// The text with what is chosen replaced, and where the cursor is after that.
    fn replaced(&self, new: &str) -> (String, usize) {
        let chosen = self.chosen();
        let room = (self.most + chosen.len()).saturating_sub(self.len());
        let clean = |letter: char| if letter.is_whitespace() { ' ' } else { letter };
        // The least of a number is never below zero in the game, so there is no sign.
        let is_wanted =
            |letter: &char| if self.limits.is_some() { letter.is_ascii_digit() } else { !letter.is_control() };
        let new: String = new.chars().map(clean).filter(is_wanted).take(room).collect();
        let cursor = chosen.start + new.chars().count();
        let (before, after) = (self.value.chars().take(chosen.start), self.value.chars().skip(chosen.end));
        (before.chain(new.chars()).chain(after).collect(), cursor)
    }

    /// Measured when it is painted, because only then the fonts are at hand.
    fn measure(&mut self, text: &mut TextBox, style: &TextStyle, fonts: &mut Fonts) {
        if text.block.is_some() && !self.stops.is_empty() {
            return;
        }
        self.stops = vec![0.0];
        for (place, letter) in text.text.char_indices() {
            let until = text.text.get(..place + letter.len_utf8()).unwrap_or_default();
            self.stops.push(fonts.layout(until, style, None).width);
        }
        text.block = Some(fonts.layout(&text.text, style, None));
    }

    fn stop(&self, letter: usize) -> f32 {
        self.stops.get(letter).or(self.stops.last()).copied().unwrap_or_default()
    }
}

impl Interface {
    /// Shows in the element what the field has.
    pub(super) fn show_field(&mut self, node: usize) {
        let own = &mut self.nodes[node];
        let (Some(field), Some(text)) = (&mut own.field, &mut own.text) else { return };
        let len = field.len();
        (field.cursor, field.anchor) = (field.cursor.min(len), field.anchor.min(len));
        let shown = if field.secret { field.value.chars().map(|_| HIDDEN).collect() } else { field.value.clone() };
        if text.text != shown {
            *text = TextBox { text: shown, ..TextBox::default() };
            field.stops.clear();
        }
        self.repaint = true;
    }

    /// The window that has to be answered before the others, if any.
    pub(super) fn modal(&self) -> Option<usize> {
        self.windows().into_iter().rev().map(|(_, node)| node).find(|&node| self.nodes[node].modal)
    }

    pub fn keyboard(&self) -> Keyboard {
        match self.focus {
            _ if self.modal().is_some() => Keyboard::Interface,
            Some(node) if self.is_main(node) => Keyboard::Shared,
            Some(_) => Keyboard::Interface,
            None => Keyboard::Game,
        }
    }

    fn is_main(&self, node: usize) -> bool {
        self.nodes[node].field.as_ref().is_some_and(|field| field.is_main)
    }

    /// The main field, also when it cannot be written in now. Of more than one, it is the last that was written in.
    pub(super) fn main_field(&self) -> Option<usize> {
        let last = self.last_main.filter(|&node| self.nodes[node].alive && self.is_main(node));
        last.or_else(|| self.nodes.alive().find(|&node| self.is_main(node)))
    }

    /// A window with its own main field takes the keyboard when it opens.
    pub(super) fn focus_main(&mut self, window: usize) {
        let main = self.nodes.alive().find(|&node| self.nodes[node].window_node == window && self.is_main(node));
        if main.is_some() {
            self.last_main = main;
            self.focus(None);
            self.rest();
        }
    }

    /// Gives the keyboard back to the main field when nobody else has it, and takes it when it was turned off.
    pub(super) fn rest(&mut self) {
        let can_write = |node: &usize| {
            !self.nodes.above(*node).any(|node| self.nodes[node].hidden || self.nodes[node].state.has(State::DISABLED))
        };
        let focus = self.focus.filter(can_write);
        let main = self.main_field().filter(can_write).filter(|_| self.modal().is_none());
        self.focus(focus.or(main));
    }

    /// Whether something is being typed.
    pub fn is_typing(&self) -> bool {
        self.focus.is_some()
    }

    /// Shows or hides the cursor of the text.
    pub fn blink(&mut self, shown: bool) {
        self.repaint |= self.focus.is_some() && self.caret != shown;
        self.caret = shown;
    }

    pub(super) fn focus(&mut self, node: Option<usize>) {
        if node == self.focus {
            return;
        }
        if let Some(old) = self.focus {
            self.settle(old);
            self.set_state(old, State::FOCUS, false);
        }
        self.focus = node;
        let Some(node) = node else { return };
        if self.is_main(node) {
            self.last_main = Some(node);
        }
        self.set_state(node, State::FOCUS, true);
        if let Some(field) = &mut self.nodes[node].field {
            field.go(usize::MAX, false);
        }
    }

    /// Fields of a window that can be typed in, in the order they were written.
    fn fields(&self, window: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut pending = vec![window];
        while let Some(node) = pending.pop() {
            let own = &self.nodes[node];
            if own.hidden || own.state.has(State::DISABLED) {
                continue;
            }
            if own.field.is_some() {
                found.push(node);
            }
            pending.extend(own.children.iter().rev());
        }
        found
    }

    /// After a window opens or closes, the first empty field of the one in front is ready to be typed in.
    pub(super) fn focus_front(&mut self) {
        let Some(modal) = self.modal() else {
            let inside = self.focus.filter(|&node| self.nodes[node].alive);
            return self.focus(inside);
        };
        if self.focus.is_some_and(|node| self.nodes[node].window_node == modal) {
            return;
        }
        let fields = self.fields(modal);
        let is_empty = |node: &&usize| self.nodes[**node].field.as_ref().is_some_and(|field| field.value.is_empty());
        self.focus(fields.iter().find(is_empty).or(fields.first()).copied());
    }

    /// Returns false when the key is not for the interface.
    pub fn key(&mut self, key: Key, shift: bool) -> bool {
        if key == Key::Escape && self.close_popups(None) {
            return true;
        }
        let Some(front) = self.focus.or_else(|| self.modal()) else {
            // With the main field turned off, these still reach its window, that may turn it on.
            let main = self.main_field();
            let name = match key {
                Key::Enter => "submit",
                Key::Escape => "cancel",
                Key::Tab if shift => "previous",
                Key::Tab => "next",
                _ => return false,
            };
            main.into_iter().for_each(|main| self.emit(name, main));
            return main.is_some();
        };
        let is_main = self.is_main(front);
        match key {
            // They walk.
            Key::Left | Key::Right | Key::Up | Key::Down if is_main && !shift => return false,
            Key::Tab if is_main => self.emit(if shift { "previous" } else { "next" }, front),
            Key::Enter => {
                self.settle(front);
                self.emit("submit", front);
            }
            Key::Escape => self.emit("cancel", front),
            Key::Up => self.emit("up", front),
            Key::Down => self.emit("down", front),
            Key::Tab => {
                let fields = self.fields(self.nodes[front].window_node);
                let now = fields.iter().position(|&node| Some(node) == self.focus);
                let last = fields.len().saturating_sub(1);
                let next = match (now, shift) {
                    (None, _) => 0,
                    (Some(now), false) => {
                        if now == last {
                            0
                        } else {
                            now + 1
                        }
                    }
                    (Some(now), true) => now.checked_sub(1).unwrap_or(last),
                };
                if let Some(&next) = fields.get(next) {
                    self.focus(Some(next));
                    self.select_all();
                }
            }
            Key::Backspace | Key::Delete => {
                if let Some(field) = self.nodes[front].field.as_mut() {
                    if field.chosen().is_empty() {
                        let other = if key == Key::Delete { field.cursor + 1 } else { field.cursor.saturating_sub(1) };
                        field.go(other, true);
                    }
                    self.write("");
                }
            }
            Key::Left | Key::Right | Key::Home | Key::End => {
                if let Some(field) = self.nodes[front].field.as_mut() {
                    let chosen = field.chosen();
                    let place = match key {
                        Key::Home => 0,
                        Key::End => usize::MAX,
                        // Leaving what was chosen goes to its end, not one letter further.
                        Key::Left if !shift && !chosen.is_empty() => chosen.start,
                        Key::Right if !shift && !chosen.is_empty() => chosen.end,
                        Key::Left => field.cursor.saturating_sub(1),
                        _ => field.cursor + 1,
                    };
                    field.go(place, shift);
                    self.repaint = true;
                }
            }
        }
        true
    }

    /// Writes where the cursor is, over what is chosen. Returns false when nothing is being typed.
    pub fn write(&mut self, text: &str) -> bool {
        let Some(node) = self.focus else { return self.modal().is_some() };
        let Some(field) = self.nodes[node].field.as_mut() else { return false };
        let (mut value, cursor) = field.replaced(text);
        let mut kept = Some(Value::Text(value.clone()));
        if let Some(limits) = &field.limits {
            let (least, most) = limits.read(&self.store.borrow(), &self.locale);
            // Too little may be the beginning of a larger number, and waits until the field is left.
            kept = value.parse::<f64>().ok().filter(|number| *number >= least).map(|number| {
                if number > most {
                    value = most.to_string();
                }
                Value::Number(number.min(most))
            });
        }
        let is_new = value != field.value;
        field.value = value;
        field.go(cursor, false);
        let path = field.path.clone();
        self.show_field(node);
        if let Some(kept) = kept.filter(|_| is_new) {
            self.store.borrow_mut().set(&path, kept);
            self.emit("change", node);
        }
        true
    }

    /// A number that was left empty or too small becomes one that can be used.
    fn settle(&mut self, node: usize) {
        let Some(field) = self.nodes[node].field.as_mut() else { return };
        let Some(limits) = &field.limits else { return };
        let (least, most) = limits.read(&self.store.borrow(), &self.locale);
        let before = self.store.borrow().get(&field.path).and_then(Value::number);
        let number = field.value.parse().ok().or(before).unwrap_or(least).clamp(least, most);
        field.value = number.to_string();
        let path = field.path.clone();
        self.show_field(node);
        if before != Some(number) {
            self.store.borrow_mut().set(&path, Value::Number(number));
            self.emit("change", node);
        }
    }

    /// Whether the event was in a field, for the menu that copies and pastes.
    pub fn is_in_field(&self, event: &Event) -> bool {
        self.nodes[event.node].alive && self.nodes[event.node].field.is_some()
    }

    pub fn select_all(&mut self) {
        if let Some(field) = self.focus.and_then(|node| self.nodes[node].field.as_mut()) {
            field.go(usize::MAX, false);
            field.anchor = 0;
            self.repaint = true;
        }
    }

    /// What is chosen, to be copied. A password never is.
    pub fn selected(&self) -> Option<String> {
        let field = self.nodes[self.focus?].field.as_ref()?;
        let chosen = field.chosen();
        let text = || field.value.chars().skip(chosen.start).take(chosen.len()).collect();
        (!field.secret && !chosen.is_empty()).then(text)
    }

    /// Puts the cursor between the letters nearest to the pointer.
    pub(super) fn point(&mut self, node: usize, at: Point, choosing: bool) {
        let inside = self.inside(node);
        let scale = self.scale;
        if let Some(field) = self.nodes[node].field.as_mut() {
            let x = (at.x - inside.x) * scale + field.shift;
            let far = |stop: &f32| (stop - x).abs();
            let nearest = field.stops.iter().enumerate().min_by(|(_, one), (_, other)| far(one).total_cmp(&far(other)));
            let nearest = nearest.map_or(0, |(letter, _)| letter);
            field.go(nearest, choosing);
            self.repaint = true;
        }
    }

    /// Where the text of an element goes.
    pub(super) fn inside(&self, node: usize) -> Rect {
        let rect = self.nodes[node].rect;
        let Ok(layout) = self.placer.layout(self.nodes[node].place) else { return rect };
        let (left, top) = (layout.border.left + layout.padding.left, layout.border.top + layout.padding.top);
        let right = layout.border.right + layout.padding.right;
        let bottom = layout.border.bottom + layout.padding.bottom;
        Rect::new(
            rect.x + left,
            rect.y + top,
            (rect.width - left - right).max(0.0),
            (rect.height - top - bottom).max(0.0),
        )
    }

    pub(super) fn paint_field(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let inside = self.inside(node).to_pixels(self.scale);
        let (is_focused, scale) = (self.focus == Some(node), self.scale);
        let own = &mut self.nodes[node];
        let style = TextStyle { wrap: false, ellipsis: false, marks: false, ..text_style(&own.style, scale) };
        let (Some(field), Some(text)) = (&mut own.field, &mut own.text) else { return };
        field.measure(text, &style, canvas.fonts);
        let caret = Rect { width: scale.round().max(1.0), ..inside };
        let place = field.stop(field.cursor);
        let shift = first_seen(field.shift, place, field.stop(usize::MAX), inside.width - caret.width);
        let free = (inside.width - field.stop(usize::MAX) - caret.width).max(0.0);
        field.shift = if is_focused { shift } else { 0.0 } - (free * own.style.text.align).round();
        canvas.list.push_clip(inside);
        let left = inside.x - field.shift;
        let chosen = field.chosen();
        if is_focused && !chosen.is_empty() {
            let (start, end) = (field.stop(chosen.start), field.stop(chosen.end));
            let area = Rect { x: left + start, width: end - start, ..inside };
            canvas.list.solid(area, own.style.selection.faded(opacity));
        }
        if field.value.is_empty() && !field.prompt.0.is_empty() {
            let (prompt, block) = &mut field.prompt;
            if block.as_ref().is_none_or(|(made_for, _)| *made_for != scale) {
                *block = Some((scale, canvas.fonts.layout(prompt, &style, None)));
            }
            if let Some((_, block)) = block {
                let color = own.style.prompt.faded(opacity);
                canvas.list.text(canvas.fonts, block, Point { x: left, y: inside.y }, color);
            }
        }
        let color = own.style.text.color.faded(opacity);
        if let Some(block) = &text.block {
            canvas.list.text(canvas.fonts, block, Point { x: left, y: inside.y }, color);
        }
        if is_focused && self.caret {
            canvas.list.solid(Rect { x: left + place, ..caret }, color);
        }
        canvas.list.pop_clip();
    }
}

/// Where a text begins to be seen: the cursor is always in sight, and there is no empty space after a long text.
/// `before` may be below zero, as it has the space before a text that is at the right.
fn first_seen(before: f32, cursor: f32, length: f32, room: f32) -> f32 {
    before.min(cursor).max(cursor - room).min((length - room).max(0.0)).max(0.0)
}

#[cfg(test)]
mod tests;
