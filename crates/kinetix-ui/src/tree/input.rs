// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::time::Instant;

use kinetix_render::{Point, Rect};

use super::carry::Carry;
use super::copies::{file_name, is_copy};
use super::node::{Action, Nodes};
use super::update::SCROLLBAR;
use super::{Event, Interface};
use crate::style::{Cursor, State};
use crate::value::Value;

/// Interface pixels for each step of the mouse wheel.
const WHEEL_STEP: f32 = 48.0;
const BUTTON_STEP: f32 = 24.0;
/// Scripts take the events every frame; more than this only if one stopped.
const MOST_EVENTS: usize = 256;

#[derive(Default)]
pub(super) struct Pointer {
    at: Option<Point>,
    /// Where it was the last time it was over the window.
    last: Point,
    pub hover: Option<usize>,
    pressed: Option<usize>,
    /// Pressed with the other button.
    pressed_right: Option<usize>,
    pub drag: Option<Drag>,
    /// What was let go, and still has its value.
    pub pulled: Option<String>,
    /// What clicks again while it is held, and when.
    pub held: Option<Held>,
    pub repeat_at: Option<Instant>,
    pub repeated: bool,
    /// How much of a step the wheel turned: some mice tell many small parts.
    turned: f32,
    /// What the steps of the sliders are multiplied by.
    stride: Option<f64>,
    shift: bool,
}

#[derive(Clone)]
pub(super) enum Held {
    Element(usize),
    /// The button of a scroll bar.
    Scroll {
        node: usize,
        part: Rect,
        by: f32,
    },
}

#[derive(Clone)]
pub(super) enum Drag {
    Slider {
        node: usize,
        path: String,
        limits: (f64, f64),
        grip: f32,
    },
    /// Window, and where in it the pointer holds.
    Window {
        node: usize,
        hold: Point,
        start: Point,
    },
    Scroll {
        node: usize,
        hold: f32,
    },
    Pull {
        node: usize,
        path: String,
        from: Point,
    },
    Panel(Carry),
    /// The height it had, and where the pointer was.
    Size {
        node: usize,
        from: f32,
        height: f32,
    },
    /// Chooses letters of a field.
    Choose {
        node: usize,
    },
    /// Chooses what it passes over. This was the last one.
    Sweep {
        node: usize,
    },
}

impl Pointer {
    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    pub fn is_over(&self) -> bool {
        self.at.is_some()
    }

    /// Where it is, or where it was before it left the window.
    pub fn place(&self) -> Point {
        self.last
    }

    pub fn forget_removed(&mut self, nodes: &Nodes) {
        let alive = |node: &usize| nodes[*node].alive;
        self.hover = self.hover.filter(alive);
        self.pressed = self.pressed.filter(alive);
        self.pressed_right = self.pressed_right.filter(alive);
        self.held = self.held.take().filter(|held| match held {
            Held::Element(node) | Held::Scroll { node, .. } => alive(node),
        });
        self.drag = self.drag.take().filter(|drag| match drag {
            Drag::Slider { node, .. } | Drag::Window { node, .. } | Drag::Scroll { node, .. } => nodes[*node].alive,
            Drag::Sweep { node } | Drag::Choose { node } | Drag::Pull { node, .. } | Drag::Size { node, .. } => {
                nodes[*node].alive
            }
            Drag::Panel(carry) => nodes[carry.node].alive,
        });
    }
}

/// Positions arrive in screen pixels.
impl Interface {
    pub(super) fn last_place(&self) -> Point {
        self.pointer.last
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        let at = Point { x: x / self.scale, y: y / self.scale };
        self.hint.moved |= self.pointer.at != Some(at);
        self.pointer.at = Some(at);
        self.pointer.last = at;
        if self.pointer.drag.is_some() {
            self.drag();
        } else {
            self.follow();
        }
    }

    /// Whether the player is holding something that is pulled.
    pub fn is_pulling(&self) -> bool {
        matches!(self.pointer.drag, Some(Drag::Pull { .. }))
    }

    /// Takes away the value of what was pulled and let go. It comes after an update, so that who follows the value also
    /// sees what was held for less than a frame.
    pub fn let_go(&mut self) -> bool {
        let path = self.pointer.pulled.take().filter(|_| !self.is_pulling());
        path.is_some_and(|path| self.store.borrow_mut().set(&path, Value::Nil))
    }

    /// Whether the pointer is over this window.
    pub fn is_over(&self, window: &str) -> bool {
        self.pointer.hover.is_some_and(|node| &*self.nodes[node].window == window)
    }

    /// How the pointer should look now. What is held decides, wherever the pointer goes.
    pub fn cursor(&self) -> Cursor {
        let held = self.pointer.pressed.filter(|_| self.pointer.drag.is_some());
        held.or(self.pointer.hover).map(|node| self.nodes[node].style.cursor).unwrap_or_default()
    }

    /// The keys that are held change how far the buttons of a slider go.
    /// ASSUMED(15.40): ten and a hundred; the numbers of the official client are not in its files.
    pub fn hold(&mut self, shift: bool, ctrl: bool) {
        self.pointer.shift = shift;
        self.pointer.stride = Some(if shift { 10.0 } else { 1.0 } * if ctrl { 100.0 } else { 1.0 });
    }

    /// How far a press goes with the keys that are held: 1, 10, 100 or 1000.
    pub fn stride(&self) -> f64 {
        self.pointer.stride.unwrap_or(1.0)
    }

    pub fn pointer_left(&mut self) {
        self.pointer.at = None;
        self.follow();
    }

    /// Updates which elements are under the pointer.
    fn follow(&mut self) {
        let hover = self.pointer.at.and_then(|at| self.hit(at));
        if hover != self.pointer.hover {
            self.mark(self.pointer.hover, State::HOVER, false);
            self.mark(hover, State::HOVER, true);
            self.pointer.hover = hover;
        }
    }

    fn mark(&mut self, node: Option<usize>, state: State, on: bool) {
        let Some(node) = node else { return };
        for node in self.nodes.above(node).collect::<Vec<_>>() {
            self.set_state(node, state, on);
        }
    }

    pub fn pointer_pressed(&mut self) {
        let Some(at) = self.pointer.at else { return };
        self.follow();
        self.stop_hint();
        if self.chooses() {
            return;
        }
        let hit = self.pointer.hover;
        self.dismiss(hit);
        self.close_popups(hit);
        let is_popup = hit.is_some_and(|hit| self.nodes[self.nodes[hit].window_node].popup);
        // Who leaves a field to press somewhere else goes back to the main one.
        let is_field = hit.is_some_and(|hit| self.nodes.above(hit).any(|node| self.nodes[node].field.is_some()));
        if !is_field && !is_popup && self.main_field().is_some() && self.modal().is_none() {
            self.focus(None);
            self.rest();
        }
        let Some(hit) = hit else { return };
        self.pointer.pressed = Some(hit);
        self.mark(Some(hit), State::ACTIVE, true);
        let above: Vec<_> = self.nodes.above(hit).collect();
        let bar = above
            .iter()
            .copied()
            .find(|&node| self.nodes[node].scroll_range > 0.0 && self.scrollbar(node).contains(at));
        if let Some(node) = bar {
            self.press_scrollbar(node, at);
            return;
        }
        self.sound_press(hit, |sounds| sounds.click);
        if above.iter().any(|&node| self.nodes[node].state.has(State::DISABLED)) {
            return;
        }
        if let Some(&node) = above.iter().find(|&&node| self.nodes[node].field.is_some()) {
            self.focus(Some(node));
            self.point(node, at, false);
            self.pointer.drag = Some(Drag::Choose { node });
            return;
        }
        let Some(node) = above.into_iter().find(|&node| !self.nodes[node].actions.is_empty()) else {
            return;
        };
        if self.nodes[node].sweeps {
            self.sweep(at, None);
            return;
        }
        if self.nodes[node].repeats {
            self.pointer.held = Some(Held::Element(node));
        }
        self.pointer.drag = self.nodes[node].actions.iter().find_map(|action| match action {
            Action::Slide { path, limits, grip } => {
                let limits = limits.read(&self.store.borrow(), &self.locale);
                Some(Drag::Slider { node, path: path.clone(), limits, grip: *grip })
            }
            Action::Pull(path) => Some(Drag::Pull { node, path: path.clone(), from: at }),
            Action::MoveWindow => {
                let node = self.nodes[node].window_node;
                Some(Drag::Window { node, hold: at, start: self.nodes[node].offset })
            }
            Action::Carry => self.start_carry(node, at),
            Action::Size => self.start_size(node, at),
            _ => None,
        });
        self.drag();
    }

    /// The other button of the mouse. It only tells who asked to know.
    pub fn pointer_pressed_right(&mut self) {
        self.follow();
        self.stop_hint();
        if self.chooses() {
            return;
        }
        let hit = self.pointer.hover;
        self.dismiss(hit);
        self.close_popups(hit);
        self.pointer.pressed_right = hit;
        if let Some(node) = hit.filter(|&node| self.nodes[node].field.is_some())
            && !self.nodes.above(node).any(|node| self.nodes[node].state.has(State::DISABLED))
        {
            self.focus(Some(node));
        }
    }

    pub fn pointer_released_right(&mut self) {
        let Some(pressed) = self.pointer.pressed_right.take() else { return };
        self.follow();
        let Some(node) = self.pointer.hover.and_then(|hit| self.shared(pressed, hit)) else { return };
        if !self.nodes.above(node).any(|node| self.nodes[node].state.has(State::DISABLED)) {
            self.emit("right-click", node);
        }
    }

    /// The smallest element that has both. Pressing in one place and releasing in another is not a click, but the parts
    /// of a button are one place.
    fn shared(&self, pressed: usize, hit: usize) -> Option<usize> {
        let same = self.nodes.above(hit).find(|&node| self.nodes.above(pressed).any(|other| other == node));
        same.filter(|&node| !self.nodes[node].through)
    }

    /// Closes the windows that only last until a press elsewhere. Returns whether there was one.
    pub fn close_popups(&mut self, hit: Option<usize>) -> bool {
        let inside = hit.map(|hit| self.nodes[hit].window_node);
        let popups = self.windows().into_iter().filter(|&(_, node)| self.nodes[node].popup && Some(node) != inside);
        let popups: Vec<_> = popups.collect();
        popups.iter().for_each(|(name, _)| self.close(name));
        !popups.is_empty()
    }

    /// The second press of two quick ones, after `pointer_pressed`.
    pub fn pointer_pressed_twice(&mut self) {
        let Some(hit) = self.pointer.pressed else { return };
        if self.nodes.above(hit).any(|node| self.nodes[node].state.has(State::DISABLED)) {
            return;
        }
        if self.nodes[hit].field.is_some() {
            self.pointer.drag = None;
            self.select_all();
        }
        let acting = self.nodes.above(hit).find(|&node| !self.nodes[node].actions.is_empty());
        if let Some(node) = acting
            && self.nodes[node].actions.iter().any(|action| matches!(action, Action::Carry))
        {
            self.pointer.drag = None;
            self.fold(node);
        }
        self.emit("double-click", hit);
    }

    /// Whether the button of the mouse is held on this part of a scroll bar.
    pub(super) fn presses(&self, node: usize, part: Rect) -> bool {
        self.pointer.drag.is_none()
            && self.pointer.at.is_some_and(|at| part.contains(at))
            && self.pointer.pressed.is_some_and(|pressed| self.nodes.above(pressed).any(|above| above == node))
    }

    fn press_scrollbar(&mut self, node: usize, at: Point) {
        let (bar, handle) = (self.scrollbar(node), self.scrollbar_handle(node));
        if at.y < bar.y + SCROLLBAR {
            self.hold_scroll(node, Rect { height: SCROLLBAR, ..bar }, -BUTTON_STEP);
        } else if at.y >= bar.bottom() - SCROLLBAR {
            let part = Rect { y: bar.bottom() - SCROLLBAR, height: SCROLLBAR, ..bar };
            self.hold_scroll(node, part, BUTTON_STEP);
        } else {
            // Outside the handle, it jumps to the pointer.
            let hold = if handle.contains(at) { at.y - handle.y } else { handle.height / 2.0 };
            self.pointer.drag = Some(Drag::Scroll { node, hold });
            self.drag();
        }
    }

    fn hold_scroll(&mut self, node: usize, part: Rect, by: f32) {
        self.scroll(node, by);
        self.sound_press(node, |sounds| sounds.scrollbar);
        self.pointer.held = Some(Held::Scroll { node, part, by });
    }

    fn drag(&mut self) {
        let (Some(at), Some(drag)) = (self.pointer.at, self.pointer.drag.clone()) else {
            return;
        };
        match drag {
            Drag::Slider { node, path, limits: (least, most), grip } => {
                let rect = self.nodes[node].rect;
                let share = (at.x - rect.x - grip / 2.0) / (rect.width - grip).max(1.0);
                let value = least + f64::from(share.clamp(0.0, 1.0)) * (most - least);
                self.store.borrow_mut().set(&path, Value::Number(value.round()));
            }
            Drag::Window { node, hold, start } => {
                self.nodes[node].offset = Point { x: start.x + at.x - hold.x, y: start.y + at.y - hold.y };
                self.restyle = true;
            }
            Drag::Pull { node, path, from } => {
                let mut store = self.store.borrow_mut();
                store.set(&format!("{path}.up"), Value::Number(f64::from(from.y - at.y)));
                store.set(&format!("{path}.right"), Value::Number(f64::from(at.x - from.x)));
                store.set(&format!("{path}.x"), Value::Number(f64::from(at.x - self.nodes[node].rect.x)));
                store.set(&format!("{path}.y"), Value::Number(f64::from(at.y - self.nodes[node].rect.y)));
            }
            Drag::Choose { node } => self.point(node, at, true),
            Drag::Sweep { node } => self.sweep(at, Some(node)),
            Drag::Panel(carry) => self.pointer.drag = Some(Drag::Panel(self.carry(carry, at))),
            Drag::Size { node, from, height } => self.size_panel(node, height + at.y - from),
            Drag::Scroll { node, hold } => {
                let bar = self.scrollbar(node);
                let room = (bar.height - 2.0 * SCROLLBAR - self.scrollbar_handle(node).height).max(1.0);
                let share = ((at.y - hold - bar.y - SCROLLBAR) / room).clamp(0.0, 1.0);
                self.scroll(node, self.nodes[node].scroll_range * share - self.nodes[node].scroll);
            }
        }
    }

    pub fn pointer_released(&mut self) {
        self.sound_release();
        let pressed = self.pointer.pressed.take();
        self.mark(pressed, State::ACTIVE, false);
        // A panel that was not moved was only clicked.
        let drag = self.pointer.drag.take().filter(|drag| !matches!(drag, Drag::Panel(carry) if !carry.moved));
        (self.pointer.held, self.pointer.repeat_at) = (None, None);
        let repeated = std::mem::take(&mut self.pointer.repeated);
        self.follow();
        match &drag {
            Some(Drag::Slider { node, .. }) => self.emit("change", *node),
            Some(Drag::Pull { node, path, .. }) => {
                self.pointer.pulled = Some(path.clone());
                self.emit("change", *node);
            }
            Some(Drag::Panel(carry)) => self.drop_panel(*carry),
            Some(Drag::Size { .. }) => self.bars.changed = true,
            _ => {}
        }
        let (Some(pressed), Some(hit)) = (pressed, self.pointer.hover) else {
            return;
        };
        let Some(node) = self.shared(pressed, hit).filter(|_| drag.is_none() && !repeated) else {
            return;
        };
        self.click(node);
    }

    pub(super) fn click(&mut self, node: usize) {
        let above: Vec<_> = self.nodes.above(node).collect();
        if above.iter().any(|&node| self.nodes[node].state.has(State::DISABLED)) {
            return;
        }
        let acting = above.into_iter().find(|&node| !self.nodes[node].actions.is_empty());
        let word = self.pointer.at.and_then(|at| self.link_at(node, at)).map(str::to_owned);
        self.emit("click", node);
        if let (Some(word), Some(event)) = (word, self.events.last_mut()) {
            event.word = word;
        }
        if let Some(acting) = acting {
            let mut changed = false;
            for action in self.nodes[acting].actions.clone() {
                changed |= self.act(&action);
                match action {
                    Action::CloseWindow => {
                        self.close(&self.nodes[acting].window.clone());
                        return;
                    }
                    Action::Fold => self.fold(acting),
                    // Choosing in an open list also closes it.
                    Action::Set(..) => self.dismiss_around(acting),
                    _ => {}
                }
            }
            if changed {
                self.emit("change", acting);
            }
        }
    }

    pub(super) fn act(&mut self, action: &Action) -> bool {
        let mut store = self.store.borrow_mut();
        let (path, value) = match action {
            Action::Toggle(path) => (path, Value::Bool(!store.get(path).is_some_and(Value::is_true))),
            Action::Set(path, value) => (path, value.evaluate(&store, &self.locale)),
            Action::Step { path, by, limits } => {
                let (least, most) = limits.read(&store, &self.locale);
                let now = store.get(path).and_then(Value::number).unwrap_or(least);
                (path, Value::Number((now + by * self.pointer.stride.unwrap_or(1.0)).clamp(least, most)))
            }
            Action::Slide { .. } | Action::Pull(_) | Action::MoveWindow | Action::CloseWindow => return false,
            Action::Carry | Action::Size | Action::Fold => return false,
        };
        // What a component keeps for itself, such as whether its list is open, is not a change for the window.
        store.set(path, value) && !path.starts_with('$')
    }

    pub(super) fn emit(&mut self, name: &'static str, node: usize) {
        if self.events.len() < MOST_EVENTS {
            let own = &self.nodes[node].window;
            let window = if is_copy(own) { file_name(own).into() } else { own.clone() };
            self.events.push(Event { name, window, word: String::new(), shift: self.pointer.shift, node });
        }
    }

    /// Closes what closes with a click elsewhere, such as an open list.
    fn dismiss(&mut self, hit: Option<usize>) {
        let inside: Vec<_> = hit.into_iter().flat_map(|hit| self.nodes.above(hit)).collect();
        let outside = self.nodes.alive().filter(|node| !inside.contains(node));
        for path in outside.filter_map(|node| self.nodes[node].dismiss.as_ref()) {
            self.store.borrow_mut().set(path, Value::Bool(false));
        }
    }

    fn dismiss_around(&mut self, node: usize) {
        for path in self.nodes.above(node).filter_map(|node| self.nodes[node].dismiss.as_ref()) {
            self.store.borrow_mut().set(path, Value::Bool(false));
        }
    }

    pub fn wheel(&mut self, steps: f32) {
        let Some(hover) = self.pointer.hover else {
            return;
        };
        let above = self.nodes.above(hover).find(|&node| self.nodes[node].scroll_range > 0.0);
        if let Some(node) = above {
            return self.scroll(node, -steps * WHEEL_STEP);
        }
        // Turning back begins again.
        self.pointer.turned = if self.pointer.turned * steps < 0.0 { steps } else { self.pointer.turned + steps };
        let name = if self.pointer.turned > 0.0 { "wheel-up" } else { "wheel-down" };
        while self.pointer.turned.abs() >= 1.0 && self.events.len() < MOST_EVENTS {
            self.pointer.turned -= self.pointer.turned.signum();
            self.emit(name, hover);
        }
        self.pointer.turned = self.pointer.turned.clamp(-1.0, 1.0);
    }

    pub(super) fn scroll(&mut self, node: usize, by: f32) {
        let own = &mut self.nodes[node];
        own.scroll = (own.scroll + by).clamp(0.0, own.scroll_range);
        self.restyle = true;
    }

    /// The element in front at this point.
    pub(super) fn hit(&self, at: Point) -> Option<usize> {
        let modal = self.modal();
        // What is raised around a modal window, as the place where the dialogs are, does not answer either.
        let answers = |&node: &usize| {
            let is_popup = self.nodes[self.nodes[node].window_node].popup;
            is_popup
                || self.is_inspector(node)
                || modal.is_none_or(|modal| self.nodes.above(node).any(|above| above == modal))
        };
        let overlay = self.overlays.iter().copied().rev().filter(answers).find_map(|node| self.hit_inside(node, at));
        let beside = || {
            let modal = &self.nodes[modal?].window;
            let windows = self.windows().into_iter().rev().map(|(_, node)| node);
            windows.filter(|&node| self.nodes[node].beside == **modal).find_map(|node| self.hit_inside(node, at))
        };
        overlay.or_else(|| self.hit_inside(modal.unwrap_or(self.root), at)).or_else(beside)
    }

    fn hit_inside(&self, node: usize, at: Point) -> Option<usize> {
        let own = &self.nodes[node];
        if own.hidden {
            return None;
        }
        let children = own.children.iter().rev().filter(|&&child| self.nodes[child].style.z_index <= 0);
        let found = children.copied().find_map(|child| self.hit_inside(child, at));
        let is_here = |rect: &Rect| rect.contains(at);
        // What is beside the top of its bar belongs to something else.
        if at.y < own.rect.y + own.style.scroll_padding && !self.scrollbar(node).contains(at) {
            return found;
        }
        found.or_else(|| {
            (!own.through && is_here(&own.rect) && is_here(&own.clip) && self.is_in_sector(node, at)).then_some(node)
        })
    }
}
