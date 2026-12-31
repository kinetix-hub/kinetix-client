// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What happens with time and not with an event: the box that explains what is under the pointer, and a button that
//! keeps clicking while it is held.

use std::time::{Duration, Instant};

use super::Interface;
use super::input::Held;
use super::node::{Pin, TextBox};
use crate::style::State;

/// How long the pointer rests before something is explained, as in the official client.
const REST: Duration = Duration::from_millis(500);
/// From the official `TibiaButton.qml`.
const FIRST_REPEAT: Duration = Duration::from_millis(350);
const NEXT_REPEAT: Duration = Duration::from_millis(60);

#[derive(Default)]
pub(super) struct Hint {
    /// The box, while it is on the screen.
    shown: Option<usize>,
    /// What it explains, or will.
    of: Option<usize>,
    at: Option<Instant>,
    pub moved: bool,
}

impl Interface {
    /// Does what is due. Returns when to do it again, if there is something to wait for.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.tick_hint(now)
            .into_iter()
            .chain(self.tick_repeat(now))
            .chain(self.tick_glides(now))
            .chain(self.tick_news(now))
            .min()
    }

    fn tick_hint(&mut self, now: Instant) -> Option<Instant> {
        let moved = std::mem::take(&mut self.hint.moved);
        if self.pointer.is_pressed() {
            return None;
        }
        let of = self.pointer.hover.and_then(|hover| self.explained(hover));
        if of != self.hint.of {
            self.hide_hint();
            self.hint.of = of;
            self.hint.at = of.map(|of| if self.nodes[of].hints_soon { now } else { now + REST });
        } else if moved && of.is_some_and(|of| !self.nodes[of].hints_soon || self.hint.shown.is_none()) {
            self.hide_hint();
            self.hint.at = of.map(|of| if self.nodes[of].hints_soon { now } else { now + REST });
        }
        let of = of?;
        if self.hint.at.is_some_and(|at| at <= now) {
            self.hint.at = None;
            self.show_hint(of);
        }
        self.hint.at
    }

    /// The nearest element that explains itself. A text that was cut is explained by the whole of it.
    fn explained(&self, node: usize) -> Option<usize> {
        self.nodes.above(node).find(|&node| !self.explanation(node).is_empty())
    }

    fn explanation(&self, node: usize) -> &str {
        let own = &self.nodes[node];
        match &own.text {
            _ if !own.hint.is_empty() => &own.hint,
            Some(text) if own.style.ellipsis && text.limit.is_some() => &text.text,
            _ => "",
        }
    }

    fn show_hint(&mut self, of: usize) {
        let text = self.explanation(of).to_owned();
        let node = self.insert("hint", Some(self.root), None);
        self.nodes[node].text = Some(TextBox { text, ..TextBox::default() });
        self.nodes[node].through = true;
        self.nodes[node].pin = Some(Pin { at: self.pointer.place(), above: true });
        self.hint.shown = Some(node);
        self.restyle = true;
    }

    fn hide_hint(&mut self) {
        if let Some(node) = self.hint.shown.take() {
            self.remove(node);
            self.restyle = true;
        }
    }

    /// Nothing is explained until the pointer moves again.
    pub(super) fn stop_hint(&mut self) {
        self.hide_hint();
        self.hint.at = None;
        self.hint.moved = false;
    }

    fn tick_repeat(&mut self, now: Instant) -> Option<Instant> {
        let held = self.pointer.held.clone()?;
        let at = *self.pointer.repeat_at.get_or_insert(now + FIRST_REPEAT);
        if at > now {
            return Some(at);
        }
        self.pointer.repeated = true;
        match held {
            Held::Element(node) => {
                let is_over = self.pointer.hover.is_some_and(|hover| self.nodes.above(hover).any(|over| over == node));
                let is_off = |node| self.nodes[node].state.has(State::DISABLED);
                if is_over && !self.nodes.above(node).any(is_off) {
                    self.click(node);
                }
            }
            Held::Scroll { node, part, by } => {
                if self.presses(node, part) {
                    self.scroll(node, by);
                }
            }
        }
        self.pointer.repeat_at = Some(now + NEXT_REPEAT);
        self.pointer.repeat_at.filter(|_| self.pointer.held.is_some())
    }
}
