// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bars at the sides of the game, the panels in them, and the ones that float over the game.

mod fit;

use std::time::{Duration, Instant};

use kinetix_render::{Point, Rect};
use taffy::Overflow;

use super::Interface;
use super::copies::{file_name, is_copy};
use crate::expression::Expression;
use crate::style::{State, declaration};
use crate::value::Value;
use fit::{Slot, fit};

/// Width of a bar in the official `TibiaStyle.qml`; the one of the files is `--sidebar-width`.
const WIDTH: f32 = 176.0;
/// What the game keeps, whatever the player opens.
// ASSUMED(15.40): the official client decides this outside of its QML.
const LEAST_GAME: f32 = 480.0;
/// Bars at one side.
// ASSUMED(15.40): the official client decides this outside of its QML.
pub const MOST_BARS: usize = 4;
/// Height of a panel whose files do not say, from `defaultInitialContentHeight`.
const LEAST_PANEL: f32 = 57.0;
/// Panels that a file can ask to be remembered.
const MOST_PLACES: usize = 64;
const MOST_CLOSED: usize = 16;
/// How long a panel that opened is marked, from the official `TibiaSidebarWidget.qml`.
const MARKED: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A place measured from the nearest corner of the screen, so that nothing is lost when the screen changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub right: bool,
    pub bottom: bool,
    pub x: f32,
    pub y: f32,
}

impl Corner {
    fn of(rect: Rect, view: Rect) -> Self {
        let right = rect.x + rect.width / 2.0 > view.width / 2.0;
        let bottom = rect.y + rect.height / 2.0 > view.height / 2.0;
        Self {
            right,
            bottom,
            x: if right { view.width - rect.right() } else { rect.x },
            y: if bottom { view.height - rect.bottom() } else { rect.y },
        }
    }

    pub(super) fn point(&self, rect: Rect, view: Rect) -> Point {
        Point {
            x: if self.right { view.width - rect.width - self.x } else { self.x },
            y: if self.bottom { view.height - rect.height - self.y } else { self.y },
        }
    }
}

/// Where a panel is, or was when it closed.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelPlace {
    pub name: String,
    pub side: Side,
    /// Counted from the edge of the screen.
    pub bar: usize,
    /// Only for the ones that float.
    pub corner: Option<Corner>,
    /// What the player chose.
    pub height: Option<f32>,
    pub folded: bool,
    pub open: bool,
}

/// What a window in a bar has more than the others. Heights in interface pixels.
#[derive(Default)]
pub struct Panel {
    pub chosen: Option<f32>,
    /// The height it has now, which can be less than what was chosen.
    pub given: f32,
    pub least: f32,
    pub most: f32,
    /// What the files ask for: least, first and most.
    pub asked: [Option<f32>; 3],
    pub corner: Option<Corner>,
    /// Where it is while the player carries it.
    pub carried: Option<Point>,
    pub glide: Option<super::carry::Glide>,
    pub news: News,
}

/// A panel that just opened is seen for a moment.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum News {
    #[default]
    Opened,
    ShownUntil(Instant),
    Over,
}

#[derive(Default)]
pub(super) struct Bars {
    /// Each one with its side, from the edge of the screen to the game.
    list: Vec<(Side, usize)>,
    /// How many the player wants at the left and at the right.
    wanted: (usize, usize),
    /// Panels that are closed.
    places: Vec<PanelPlace>,
    /// The last panel that asked for room. It is not the one closed to give it.
    pub newest: Option<usize>,
    /// Titles of the panels that had no room.
    closed: Vec<String>,
    pub changed: bool,
    /// What shows where a panel would be dropped.
    pub mark: Option<usize>,
    /// Over the first bar, for what always is there.
    pane: usize,
    pane_height: f32,
    /// Two panels changed places, and are not there yet.
    pub swapped: bool,
}

impl Interface {
    /// Makes the bars of an empty screen.
    pub(super) fn build_bars(&mut self) {
        let (left, right) = self.bars.wanted;
        self.bars.list.clear();
        (self.bars.newest, self.bars.mark, self.bars.swapped) = (None, None, false);
        if left + right == 0 {
            self.bars.wanted = (0, 1);
        }
        self.bars.pane = self.insert_area("pane", self.root);
        self.bars.pane_height = 0.0;
        self.areas.push(self.bars.pane);
        self.match_bars();
    }

    /// How many bars there are at each side. There is always one.
    pub fn set_bars(&mut self, left: usize, right: usize) {
        let mut wanted = (left.min(MOST_BARS), right.min(MOST_BARS));
        if wanted == (0, 0) {
            wanted = (0, 1);
        }
        if wanted != self.bars.wanted {
            self.bars.wanted = wanted;
            self.match_bars();
            self.bars.changed = true;
        }
    }

    pub fn bars(&self) -> (usize, usize) {
        self.bars.wanted
    }

    fn bars_at(&self, side: Side) -> Vec<usize> {
        self.bars.list.iter().filter(|(own, _)| *own == side).map(|&(_, node)| node).collect()
    }

    fn match_bars(&mut self) {
        let sides = [(Side::Left, "left", self.bars.wanted.0), (Side::Right, "right", self.bars.wanted.1)];
        for (side, name, wanted) in sides {
            let area = self.nodes.alive().find(|&node| self.nodes[node].tag == "area" && self.nodes[node].id == name);
            let Some(area) = area else { continue };
            for _ in self.bars_at(side).len()..wanted {
                // New bars are beside the game.
                let pane = Some(self.bars.pane);
                let before = self.nodes[area].children.first().copied().filter(|_| side == Side::Right);
                let before = before.or(pane.filter(|&pane| self.nodes[pane].parent == Some(area)));
                let bar = self.insert("sidebar", Some(area), before);
                self.nodes[bar].through = true;
                self.bars.list.push((side, bar));
                self.areas.insert(0, bar);
            }
        }
        // The panels of a bar that goes away move to the nearest one.
        for (side, _, wanted) in sides {
            for bar in self.bars_at(side).into_iter().skip(wanted).rev() {
                self.bars.list.retain(|&(_, node)| node != bar);
                self.areas.retain(|&node| node != bar);
                let next = self.bar_near(side, usize::MAX);
                for panel in self.nodes[bar].children.clone() {
                    self.move_panel(panel, next, usize::MAX);
                }
                self.remove(bar);
            }
        }
        self.place_pane();
        self.restyle = true;
    }

    /// Puts it over the first bar at the right, or at the left when there is none.
    fn place_pane(&mut self) {
        let (pane, bar) = (self.bars.pane, self.bar_near(Side::Right, 0));
        let Some(area) = self.nodes[bar].parent else { return };
        for &(_, other) in &self.bars.list.clone() {
            self.nodes[other].inline.clear();
        }
        self.bars.pane_height = 0.0;
        if self.nodes[pane].parent != Some(area) {
            if let Some(old) = self.nodes[pane].parent {
                self.nodes[old].children.retain(|&child| child != pane);
                self.place_children(old);
            }
            self.nodes[area].children.push(pane);
            self.nodes[pane].parent = Some(area);
            self.place_children(area);
        }
    }

    /// The first bar begins where the pane ends.
    fn settle_pane(&mut self) {
        let pane = self.bars.pane;
        let shown = self.nodes[pane].children.iter().any(|&child| !self.nodes[child].hidden);
        if self.nodes[pane].hidden == shown {
            self.nodes[pane].hidden = !shown;
            self.restyle = true;
        }
        let height = if shown { self.nodes[pane].rect.height } else { 0.0 };
        if (height - self.bars.pane_height).abs() > 0.01 {
            let bar = self.bar_near(Side::Right, 0);
            let style = declaration("margin-top", &format!("{height}px"), &self.library.sheet.variables);
            self.nodes[bar].inline = style.into_iter().collect();
            self.bars.pane_height = height;
            self.restyle = true;
        }
    }

    /// The bar with this number, or the nearest to it.
    fn bar_near(&self, side: Side, number: usize) -> usize {
        let own = self.bars_at(side);
        let bars = if own.is_empty() { self.bars.list.iter().map(|&(_, node)| node).collect() } else { own };
        bars.get(number).or(bars.last()).copied().unwrap_or(self.root)
    }

    fn bars_with_room(&self) -> usize {
        (((self.view.width - LEAST_GAME) / WIDTH).max(1.0)) as usize
    }

    pub fn can_add_bar(&self, side: Side) -> bool {
        let (left, right) = self.bars.wanted;
        let own = if side == Side::Left { left } else { right };
        own < MOST_BARS && left + right < self.bars_with_room()
    }

    pub fn can_remove_bar(&self, side: Side) -> bool {
        let (left, right) = self.bars.wanted;
        left + right > 1 && (if side == Side::Left { left } else { right }) > 0
    }

    /// In a small window the bars nearest to the game are not shown. They come back when there is room.
    pub(super) fn show_bars(&mut self) {
        let (mut left, mut right) = self.bars.wanted;
        while left + right > self.bars_with_room() {
            if left >= right { left -= 1 } else { right -= 1 }
        }
        for (side, shown) in [(Side::Left, left), (Side::Right, right)] {
            for (number, bar) in self.bars_at(side).into_iter().enumerate() {
                self.nodes[bar].hidden = number >= shown;
            }
        }
    }

    pub(super) fn is_bar(&self, node: usize) -> bool {
        self.bars.list.iter().any(|&(_, bar)| bar == node)
    }

    /// The bar on the screen with this horizontal place.
    pub(super) fn bar_at(&self, x: f32) -> Option<usize> {
        let shown = self.bars.list.iter().map(|&(_, bar)| bar).filter(|&bar| !self.nodes[bar].hidden);
        shown.into_iter().find(|&bar| (self.nodes[bar].rect.x..self.nodes[bar].rect.right()).contains(&x))
    }

    pub(super) fn floating_area(&self) -> usize {
        let area = self.areas.iter().copied().find(|&node| self.nodes[node].id == "floating");
        area.unwrap_or(self.root)
    }

    /// Whether the window is in a bar or floats, and not a dialog that looks like a panel.
    pub(super) fn is_placed(&self, node: usize) -> bool {
        self.nodes[node].panel.is_some()
            && self.nodes[node].parent.is_some_and(|area| self.is_bar(area) || self.nodes[area].id == "floating")
    }

    /// Where a panel opens: where it was, or in the first bar of its side that has room.
    pub(super) fn area_for_panel(&self, name: &str, side: Side) -> usize {
        if let Some(place) = self.bars.places.iter().find(|place| place.name == name) {
            return if place.corner.is_some() { self.floating_area() } else { self.bar_near(place.side, place.bar) };
        }
        let free = |bar: &usize| {
            let used: f32 = self.nodes[*bar].children.iter().map(|&panel| self.nodes[panel].rect.height).sum();
            !self.nodes[*bar].hidden && self.nodes[*bar].rect.height - used >= LEAST_PANEL
        };
        self.bars_at(side).into_iter().find(free).unwrap_or_else(|| self.bar_near(side, 0))
    }

    /// Gives a window that just opened in a bar what it had before.
    pub(super) fn start_panel(&mut self, node: usize) {
        let name = self.nodes[node].window.clone();
        let place = self.bars.places.iter().position(|place| *place.name == *name);
        let place = place.map(|index| self.bars.places.remove(index));
        let mut panel = Panel::default();
        if let Some(place) = place {
            (panel.chosen, panel.corner) = (place.height, place.corner);
            self.nodes[node].state.set(State::CHECKED, place.folded);
        }
        self.nodes[node].panel = Some(panel);
        self.bars.newest = Some(node);
        self.bars.changed = true;
    }

    /// What a panel is remembered by.
    fn place_of(&self, node: usize, open: bool) -> Option<PanelPlace> {
        let own = &self.nodes[node];
        let (panel, area) = (own.panel.as_ref()?, own.parent?);
        let side = self.bars.list.iter().find(|&&(_, bar)| bar == area).map_or(Side::Right, |&(side, _)| side);
        Some(PanelPlace {
            name: own.window.to_string(),
            side,
            bar: self.bars_at(side).iter().position(|&bar| bar == area).unwrap_or_default(),
            corner: panel.corner,
            height: panel.chosen,
            folded: own.state.has(State::CHECKED),
            open,
        })
    }

    /// Called when a window closes.
    pub(super) fn remember_panel(&mut self, node: usize) {
        if self.is_placed(node)
            && let Some(place) = self.place_of(node, false)
        {
            self.bars.places.push(place);
            self.bars.changed = true;
        }
    }

    /// Where every panel is, in order, and where the closed ones were.
    pub fn panel_places(&self) -> Vec<PanelPlace> {
        let bars = [Side::Left, Side::Right].into_iter().flat_map(|side| self.bars_at(side));
        let bars = bars.chain([self.floating_area()]);
        let open = bars.flat_map(|area| &self.nodes[area].children).filter_map(|&node| self.place_of(node, true));
        open.chain(self.bars.places.iter().cloned()).collect()
    }

    /// Opens the panels that were open and remembers the others. What is not a panel is ignored: the list comes from a
    /// file that anyone can change.
    pub fn restore_panels(&mut self, places: Vec<PanelPlace>) {
        for place in places.into_iter().take(MOST_PLACES) {
            let window = self.library.windows.get(file_name(&place.name));
            let is_panel = window.is_some_and(|window| {
                window.attributes.iter().any(|attribute| {
                    let dock = Expression::Literal(Value::Text("left".into()));
                    let other = Expression::Literal(Value::Text("right".into()));
                    attribute.name == "dock" && (attribute.value == dock || attribute.value == other)
                })
            });
            let is_known = self.bars.places.iter().any(|known| known.name == place.name);
            if !is_panel || is_known || self.is_open(&place.name) {
                continue;
            }
            // What a copy shows is not there yet.
            let (name, open) = (place.name.clone(), place.open && !is_copy(&place.name));
            self.bars.places.push(PanelPlace { open: false, ..place });
            if open && let Err(errors) = self.open(&name) {
                errors.iter().for_each(|error| self.report(error.to_string()));
            }
        }
    }

    /// Closes every panel and forgets where all of them were.
    pub fn forget_panels(&mut self) {
        let areas = self.bars.list.iter().map(|&(_, bar)| bar).chain([self.floating_area()]);
        let panels: Vec<_> = areas.flat_map(|area| self.nodes[area].children.clone()).collect();
        for panel in panels {
            if self.nodes[panel].panel.is_some() {
                let name = self.nodes[panel].window.clone();
                self.close(&name);
            }
        }
        self.bars.places.clear();
        self.bars.closed.clear();
        self.bars.newest = None;
    }

    /// Before the files are read again, with every window about to be made once more.
    pub(super) fn keep_places(&mut self) {
        self.bars.places = self.panel_places();
    }

    /// Whether something about the panels changed since the last time.
    pub fn take_panel_changes(&mut self) -> bool {
        std::mem::take(&mut self.bars.changed)
    }

    /// Titles of the panels that were closed because there was no room.
    pub fn take_closed_panels(&mut self) -> Vec<String> {
        std::mem::take(&mut self.bars.closed)
    }

    /// Puts a panel in another place of the screen.
    pub(super) fn move_panel(&mut self, node: usize, area: usize, index: usize) {
        if let Some(old) = self.nodes[node].parent {
            self.nodes[old].children.retain(|&child| child != node);
            self.place_children(old);
        }
        let index = index.min(self.nodes[area].children.len());
        self.nodes[area].children.insert(index, node);
        self.nodes[node].parent = Some(area);
        self.place_children(area);
        self.bars.changed = true;
        self.restyle = true;
    }

    /// Lets a panel float where it is.
    pub(super) fn float_panel(&mut self, node: usize, rect: Rect) {
        let area = self.floating_area();
        self.move_panel(node, area, usize::MAX);
        let corner = Corner::of(rect, self.whole_view());
        if let Some(panel) = &mut self.nodes[node].panel {
            panel.corner = Some(corner);
        }
    }

    pub(super) fn whole_view(&self) -> Rect {
        Rect::new(0.0, 0.0, self.view.width, self.view.height)
    }

    /// Marks the panels that opened, and returns when the marks have to go away.
    pub(super) fn tick_news(&mut self, now: Instant) -> Option<Instant> {
        let mut next = None;
        for (_, node) in self.windows() {
            let Some(panel) = &mut self.nodes[node].panel else { continue };
            let is_marked = match panel.news {
                News::Over => continue,
                News::ShownUntil(until) if until <= now => {
                    panel.news = News::Over;
                    false
                }
                News::ShownUntil(until) => {
                    next = Some(next.map_or(until, |next: Instant| next.min(until)));
                    continue;
                }
                News::Opened => {
                    panel.news = News::ShownUntil(now + MARKED);
                    next = Some(next.map_or(now + MARKED, |next| next.min(now + MARKED)));
                    true
                }
            };
            self.set_state(node, State::NEW, is_marked);
        }
        next
    }

    /// Shows only the title of the panel around this element, or all of it again.
    pub(super) fn fold(&mut self, node: usize) {
        let Some(node) = self.nodes.above(node).find(|&node| self.nodes[node].panel.is_some()) else { return };
        let folded = !self.nodes[node].state.has(State::CHECKED);
        self.set_state(node, State::CHECKED, folded);
        if self.is_placed(node) {
            if !folded {
                self.bars.newest = Some(node);
            }
            self.bars.changed = true;
        }
    }

    /// Gives the panels their heights, after everything was placed. What does not fit is closed.
    pub(super) fn settle_panels(&mut self) {
        self.bars.swapped = false;
        self.settle_pane();
        for &(_, bar) in &self.bars.list.clone() {
            let room = self.nodes[bar].rect.height;
            if self.nodes[bar].hidden || room <= 0.0 {
                continue;
            }
            let panels = self.nodes[bar].children.clone();
            let slots: Vec<_> = panels.iter().map(|&panel| self.measure_panel(panel)).collect();
            let keep = panels.iter().position(|&panel| Some(panel) == self.bars.newest);
            for (&panel, height) in panels.iter().zip(fit(&slots, room, keep)) {
                match height {
                    Some(height) => self.give(panel, height),
                    None => {
                        if self.bars.closed.len() < MOST_CLOSED {
                            self.bars.closed.push(self.title_of(panel));
                        }
                        let name = self.nodes[panel].window.clone();
                        self.close(&name);
                    }
                }
            }
        }
        for panel in self.nodes[self.floating_area()].children.clone() {
            let slot = self.measure_panel(panel);
            self.give(panel, slot.wanted.clamp(slot.least, slot.most).min(self.view.height));
        }
    }

    fn give(&mut self, node: usize, height: f32) {
        if let Some(panel) = self.nodes[node].panel.as_mut().filter(|panel| (panel.given - height).abs() > 0.01) {
            panel.given = height;
            self.restyle = true;
        }
    }

    fn title_of(&self, node: usize) -> String {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            if let Some(text) = &self.nodes[node].text {
                return text.text.clone();
            }
            pending.extend(self.nodes[node].children.iter().rev());
        }
        String::new()
    }

    /// How high a panel can be. Without a `max-height` it never is higher than what it has to show.
    fn measure_panel(&mut self, node: usize) -> Slot {
        let own = &self.nodes[node];
        let mut pending = own.children.clone();
        let mut whole = f32::INFINITY;
        while let Some(node) = pending.pop().filter(|_| own.rect.height > 0.0) {
            let inner = &self.nodes[node];
            if inner.style.layout.overflow.y == Overflow::Scroll {
                whole = own.rect.height - inner.rect.height + inner.content;
                break;
            }
            pending.extend(&inner.children);
        }
        let folded = own.state.has(State::CHECKED);
        let Some(panel) = &mut self.nodes[node].panel else {
            return Slot { least: LEAST_PANEL, wanted: LEAST_PANEL, most: LEAST_PANEL };
        };
        let [least, first, most] = panel.asked;
        if folded {
            // The files say how high only the title is.
            let title = first.unwrap_or(LEAST_PANEL);
            (panel.least, panel.most) = (title, title);
            return Slot { least: title, wanted: title, most: title };
        }
        panel.most = most.unwrap_or(whole);
        panel.least = least.unwrap_or(LEAST_PANEL).min(panel.most);
        Slot { least: panel.least, wanted: panel.chosen.or(first).unwrap_or(panel.least), most: panel.most }
    }
}
