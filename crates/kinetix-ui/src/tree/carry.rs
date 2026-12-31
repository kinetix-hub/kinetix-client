// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A panel that the player carries to another place, or makes higher.

use std::time::{Duration, Instant};

use kinetix_render::{Point, Rect};

use super::Interface;
use super::input::Drag;
use crate::style::declaration;

/// Less than this is a click and not a pull.
const STARTS: f32 = 4.0;
/// How far to the side it has to go to leave the bar, from `dragStickTreshold`.
const LEAVES: f32 = 25.0;
/// How long it takes to go to its place, from `moveBackAnimation`.
const GLIDE: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(16);

/// On the way to where it was dropped.
pub struct Glide {
    from: Point,
    start: Option<Instant>,
    /// What is still missing, from 1 to 0.
    left: f32,
}

impl Glide {
    /// Where it is now, for a panel that goes to this place.
    pub fn point(&self, to: Point) -> Point {
        Point { x: to.x + (self.from.x - to.x) * self.left, y: to.y + (self.from.y - to.y) * self.left }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Carry {
    pub node: usize,
    start: Point,
    /// Where in the panel the pointer holds.
    hold: Point,
    pub moved: bool,
    free: bool,
}

impl Interface {
    pub(super) fn start_carry(&self, node: usize, at: Point) -> Option<Drag> {
        let node = self.nodes[node].window_node;
        let rect = self.nodes[node].rect;
        let free = self.nodes[node].parent == Some(self.floating_area());
        let hold = Point { x: at.x - rect.x, y: at.y - rect.y };
        let carry = Carry { node, start: at, hold, moved: false, free };
        self.is_placed(node).then_some(Drag::Panel(carry))
    }

    /// Follows the pointer. In its own bar the others make room at once; the other bars only show that it can go there.
    pub(super) fn carry(&mut self, mut carry: Carry, at: Point) -> Carry {
        let (dx, dy) = ((at.x - carry.start.x).abs(), (at.y - carry.start.y).abs());
        if !carry.moved && dx.max(dy) < STARTS {
            return carry;
        }
        carry.moved = true;
        carry.free |= dx > LEAVES;
        let node = carry.node;
        let Some(area) = self.nodes[node].parent else { return carry };
        let (rect, home) = (self.nodes[node].rect, self.nodes[area].rect);
        let room = if carry.free { self.whole_view() } else { Rect { width: rect.width, ..home } };
        let place = Rect {
            x: (at.x - carry.hold.x).min(room.right() - rect.width).max(room.x),
            y: (at.y - carry.hold.y).min(room.bottom() - rect.height).max(room.y),
            ..rect
        };
        if let Some(panel) = &mut self.nodes[node].panel {
            panel.carried = Some(Point { x: place.x, y: place.y });
            panel.glide = None;
        }
        self.restyle = true;
        let over = self.bar_at(place.x + place.width / 2.0);
        if over == Some(area) {
            self.make_room(node, area, place);
        }
        self.mark_drop(over.filter(|&bar| bar != area));
        carry
    }

    /// Changes places with the neighbour whose middle was reached.
    fn make_room(&mut self, node: usize, bar: usize, place: Rect) {
        let panels = &self.nodes[bar].children;
        let Some(index) = panels.iter().position(|&panel| panel == node).filter(|_| !self.bars.swapped) else { return };
        let middle = |panel: &usize| self.home_of(*panel).y + self.nodes[*panel].rect.height / 2.0;
        let below = panels.get(index + 1).is_some_and(|next| place.bottom() > middle(next));
        let above = index.checked_sub(1).filter(|&above| panels.get(above).is_some_and(|last| place.y < middle(last)));
        let other = if below { Some(index + 1) } else { above };
        if let Some(other) = other {
            self.nodes[bar].children.swap(index, other);
            self.place_children(bar);
            self.bars.swapped = true;
        }
    }

    /// Where a panel of a bar is when nobody carries it.
    fn home_of(&self, node: usize) -> Point {
        let rect = self.nodes[node].rect;
        Point { x: rect.x, y: rect.y }
    }

    /// Shows, or stops showing, where the panel would go.
    fn mark_drop(&mut self, bar: Option<usize>) {
        if let Some(node) = self.bars.mark.take() {
            self.remove(node);
            self.restyle = true;
        }
        let Some(rect) = bar.map(|bar| self.nodes[bar].rect) else { return };
        let node = self.insert("drop-place", Some(self.root), None);
        self.nodes[node].through = true;
        let sides = [("left", rect.x), ("top", rect.y), ("width", rect.width), ("height", rect.height)];
        let variables = &self.library.sheet.variables;
        let style = sides.map(|(name, size)| declaration(name, &format!("{size}px"), variables));
        self.nodes[node].inline = style.into_iter().flatten().collect();
        self.bars.mark = Some(node);
        self.restyle = true;
    }

    pub(super) fn drop_panel(&mut self, carry: Carry) {
        self.mark_drop(None);
        let node = carry.node;
        let rect = self.nodes[node].rect;
        let Some(panel) = &mut self.nodes[node].panel else { return };
        let Some(from) = panel.carried.take() else { return };
        let rect = Rect { x: from.x, y: from.y, ..rect };
        self.restyle = true;
        self.bars.changed = true;
        let over = self.bar_at(rect.x + rect.width / 2.0);
        if over.is_none() && carry.free {
            return self.float_panel(node, rect);
        }
        if let Some(bar) = over.filter(|&bar| Some(bar) != self.nodes[node].parent) {
            let middle = rect.y + rect.height / 2.0;
            let before = |panel: &&usize| {
                let own = self.nodes[**panel].rect;
                own.y + own.height / 2.0 < middle
            };
            let index = self.nodes[bar].children.iter().filter(before).count();
            self.move_panel(node, bar, index);
            self.bars.newest = Some(node);
        }
        if let Some(panel) = &mut self.nodes[node].panel {
            panel.corner = None;
            panel.glide = Some(Glide { from, start: None, left: 1.0 });
        }
    }

    /// Moves the panels that were dropped. Returns when to do it again.
    pub(super) fn tick_glides(&mut self, now: Instant) -> Option<Instant> {
        let gliding: Vec<_> = self.nodes.alive().filter(|&node| self.nodes[node].is_gliding()).collect();
        for &node in &gliding {
            let Some(panel) = &mut self.nodes[node].panel else { continue };
            let Some(glide) = &mut panel.glide else { continue };
            let gone = now.duration_since(*glide.start.get_or_insert(now)).as_secs_f32() / GLIDE.as_secs_f32();
            glide.left = (1.0 - gone).max(0.0).powi(3);
            if gone >= 1.0 {
                panel.glide = None;
            }
        }
        self.restyle |= !gliding.is_empty();
        gliding.iter().any(|&node| self.nodes[node].is_gliding()).then(|| now + FRAME)
    }

    pub(super) fn start_size(&self, node: usize, at: Point) -> Option<Drag> {
        let node = self.nodes[node].window_node;
        let height = self.nodes[node].rect.height;
        self.is_placed(node).then_some(Drag::Size { node, from: at.y, height })
    }

    /// The ones below give what it needs, until they have nothing more to give.
    pub(super) fn size_panel(&mut self, node: usize, height: f32) {
        let own = &self.nodes[node];
        let Some(area) = own.parent else { return };
        let below = self.nodes[area].children.iter().skip_while(|&&panel| panel != node).skip(1);
        let kept: f32 = if self.is_bar(area) {
            below.filter_map(|&panel| self.nodes[panel].panel.as_ref()).map(|panel| panel.least).sum()
        } else {
            0.0
        };
        let room = self.nodes[area].rect.bottom() - own.rect.y - kept;
        if let Some(panel) = &mut self.nodes[node].panel {
            panel.chosen = Some(height.min(panel.most).min(room).max(panel.least).round());
            self.restyle = true;
        }
    }
}
