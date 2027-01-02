// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::rc::Rc;

use kinetix_render::{Fonts, Marks, Point, Rect, Size, TextStyle};
use taffy::{AvailableSpace, Display, FlexDirection, Overflow, Position, compute_leaf_layout};

use super::Interface;
use super::copies::file_name;
use super::node::{Layer, Nodes, Pin, Target, TextBox};
use super::sector::read_sector;
use crate::style::{State, Style, declaration};
use crate::value::overlap;

/// Width of the bar of an element that scrolls.
pub(super) const SCROLLBAR: f32 = 12.0;
/// Over windows and open lists, and below what explains.
const CARRIED: i32 = 15;
/// More squares than an image can have.
const MOST_CELLS: f64 = 1_000_000.0;
/// Placing can change what the styles ask (`@container`) or need a scroll bar, and then is done again.
const MOST_PASSES: usize = 5;

impl Interface {
    /// Brings the screen up to date with the data. Returns whether there is something new to draw.
    pub fn update(&mut self, fonts: &mut Fonts) -> bool {
        let changes = self.store.borrow_mut().take_changes();
        if !changes.is_empty() {
            let changed = |path: &str| changes.iter().any(|change| overlap(change, path));
            self.refill(changed);
            self.follow_logs(changed);
            let mut outdated = Vec::new();
            for node in self.nodes.alive() {
                let mut seen = false;
                for binding in &self.nodes[node].bindings {
                    binding.value.paths(&mut |path| seen |= changed(path));
                }
                if seen {
                    outdated.push(node);
                }
            }
            outdated.into_iter().for_each(|node| self.refresh(node));
        }
        let repaint = std::mem::take(&mut self.repaint);
        if !self.restyle {
            let new_lines = self.logs_changed;
            if new_lines {
                self.place_logs(fonts);
            }
            return repaint || new_lines;
        }
        self.show_bars();
        for _ in 0..MOST_PASSES {
            self.restyle = false;
            self.apply_styles();
            self.place(fonts);
            self.settle_panels();
            self.scroll_to_revealed();
            self.scroll_to_cursor();
            if !self.restyle {
                break;
            }
        }
        self.restyle = false;
        self.bars.newest = None;
        self.place_logs(fonts);
        self.sound_opened();
        self.rest();
        true
    }

    /// Scrolls only as much as needed to see the element that was asked for.
    fn scroll_to_revealed(&mut self) {
        let Some(node) = self.reveal.take() else { return };
        let above = self.nodes.above(node).skip(1).find(|&node| self.nodes[node].scroll_range > 0.0);
        let Some(list) = above else { return };
        let (own, view) = (self.nodes[node].rect, self.nodes[list].rect);
        let top = view.y + self.nodes[list].style.scroll_padding;
        let by = (own.bottom() - view.bottom()).max(0.0) + (own.y - top).min(0.0);
        if by != 0.0 {
            self.scroll(list, by);
        }
    }

    pub(super) fn refresh_all(&mut self) {
        let nodes: Vec<_> = self.nodes.alive().collect();
        nodes.into_iter().for_each(|node| self.refresh(node));
        self.restyle = true;
    }

    /// Works out again what the expressions of an element say.
    pub(super) fn refresh(&mut self, node: usize) {
        let store = self.store.clone();
        let store = store.borrow();
        let bindings = std::mem::take(&mut self.nodes[node].bindings);
        for binding in &bindings {
            let value = binding.value.evaluate(&store, &self.locale);
            match binding.target {
                Target::Text => {
                    let text = value.to_string();
                    if let Some(own) = self.nodes[node].text.as_mut().filter(|own| own.text != text) {
                        *own = TextBox { text, ..TextBox::default() };
                        let _ = self.placer.mark_dirty(self.nodes[node].place);
                        self.restyle = true;
                    }
                }
                Target::Class => {
                    let classes: Vec<_> = value.to_string().split_whitespace().map(str::to_owned).collect();
                    self.restyle |= self.nodes[node].bound_classes != classes;
                    self.nodes[node].bound_classes = classes;
                }
                Target::Shown => {
                    self.restyle |= self.nodes[node].hidden == value.is_true();
                    self.nodes[node].hidden = !value.is_true();
                }
                Target::Disabled => self.set_state(node, State::DISABLED, value.is_true()),
                Target::Hint => self.nodes[node].hint = value.to_string(),
                Target::Prompt => {
                    if let Some(field) = &mut self.nodes[node].field {
                        field.prompt = (value.to_string(), None);
                    }
                    self.repaint = true;
                }
                Target::Value | Target::Secret | Target::Most | Target::Fixed => {
                    if let Some(field) = &mut self.nodes[node].field {
                        match binding.target {
                            Target::Secret => field.secret = value.is_true(),
                            Target::Fixed => field.is_fixed = value.is_true(),
                            Target::Most => field.most = value.number().unwrap_or_default().max(0.0) as usize,
                            _ => field.value = value.to_string(),
                        }
                    }
                    self.show_field(node);
                }
                Target::Reveal => {
                    let is_new = value.is_true() && !self.nodes[node].revealed;
                    self.nodes[node].revealed = value.is_true();
                    if is_new {
                        self.reveal = Some(node);
                        self.restyle = true;
                    }
                }
                Target::Thing => self.repaint = true,
                Target::Drawn => {
                    self.nodes[node].drawn = Some(value.to_string());
                    self.repaint = true;
                }
                Target::Valued => {
                    self.nodes[node].is_valued = value.is_true();
                    self.repaint = true;
                }
                Target::Cell => {
                    let cell =
                        value.number().filter(|&cell| (0.0..=MOST_CELLS).contains(&cell)).map(|cell| cell as u32);
                    self.nodes[node].cell = Some(cell);
                    self.repaint = true;
                }
                Target::Sector => {
                    let sector = read_sector(&value);
                    if sector.is_none() && value.is_true() && !binding.value.lacks_data(&store) {
                        self.report(format!("sector of '{}': write it as '0 50 180 270'", self.nodes[node].tag));
                    }
                    self.nodes[node].sector = sector;
                    self.repaint = true;
                }
                Target::Checked => self.set_state(node, State::CHECKED, value.is_true()),
                Target::Style => {
                    let read = value.to_string();
                    let lines = read.split(';').filter(|line| !line.trim().is_empty()).map(|line| {
                        let (name, value) =
                            line.split_once(':').ok_or_else(|| format!("'{line}' is not 'name: value'"))?;
                        declaration(name.trim(), value.trim(), &self.library.sheet.variables)
                    });
                    match lines.collect() {
                        Ok(setters) => self.nodes[node].inline = setters,
                        // Without data yet, as when files are being checked, the value has nothing to be read.
                        Err(_) if binding.value.lacks_data(&store) => {}
                        Err(reason) => self.report(format!("style of '{}': {reason}", self.nodes[node].tag)),
                    }
                    self.restyle = true;
                }
            }
        }
        self.nodes[node].bindings = bindings;
    }

    pub(super) fn set_state(&mut self, node: usize, state: State, on: bool) {
        if self.nodes[node].state.has(state) != on {
            self.nodes[node].state.set(state, on);
            self.restyle = true;
        }
    }

    /// What `@container` asks about: the width of the window, or anything before it has one.
    pub(super) fn width_around(&self, node: usize) -> f32 {
        match self.nodes[self.nodes[node].window_node].rect.width {
            0.0 => f32::INFINITY,
            width => width,
        }
    }

    /// Parents before children, as children inherit how the text looks and whether they are off.
    fn apply_styles(&mut self) {
        let library = self.library.clone();
        let mut pending = vec![self.root];
        while let Some(node) = pending.pop() {
            let mut asked = None;
            let is_inside_off = self.nodes[node].parent.is_some_and(|parent| self.nodes[parent].off);
            let parent = self.nodes[node].parent.map(|parent| &self.nodes[parent]);
            let last = parent.and_then(|parent| parent.children.iter().rev().find(|&&child| !self.nodes[child].hidden));
            let is_last = last == Some(&node);
            self.nodes[node].state.set(State::LAST, is_last);
            self.nodes[node].off = is_inside_off || self.nodes[node].state.has(State::DISABLED);
            let own = &self.nodes[node];
            let inherited = own.parent.map_or_else(Default::default, |parent| self.nodes[parent].style.text.clone());
            let mut style = Style::inheriting(&inherited);
            let row = own.tag == "row";
            style.layout.flex_direction = if row { FlexDirection::Row } else { FlexDirection::Column };
            // So that `position: absolute` is always measured from the element it is written in.
            style.layout.position = Position::Relative;
            let width = self.width_around(node);
            let words =
                [&own.tag, &own.id].into_iter().chain(&own.classes).chain(&own.bound_classes).map(String::as_str);
            library.sheet.apply(self.nodes.element(node), words, file_name(&own.window), width, &mut style);
            // The files say how high only the title of a panel is.
            if own.panel.is_none() || !own.state.has(State::CHECKED) {
                own.inline.iter().for_each(|setter| setter(&mut style));
            }
            if own.hidden {
                style.layout.display = Display::None;
            }
            if let Some(panel) = own.panel.as_ref().filter(|_| own.window_node == node) {
                let height =
                    if panel.given > 0.0 { taffy::Dimension::length(panel.given) } else { style.layout.size.height };
                let layout = &style.layout;
                asked = Some([
                    taffy::Dimension::from(layout.min_size.height).into_option(),
                    layout.size.height.into_option(),
                    taffy::Dimension::from(layout.max_size.height).into_option(),
                ]);
                if self.is_placed(node) {
                    (style.layout.size.height, style.layout.flex_shrink) = (height, 0.0);
                    (style.layout.min_size.height, style.layout.max_size.height) =
                        (taffy::LengthPercentageAuto::auto(), taffy::LengthPercentageAuto::auto());
                }
                if own.is_carried() {
                    style.z_index = CARRIED;
                }
            }
            if node == self.root {
                style.layout.size = taffy::Size::from_lengths(self.view.width, self.view.height);
            }
            if style.layout.overflow.y == Overflow::Scroll && (own.scroll_range > 0.0 || style.always_scrolls) {
                style.layout.scrollbar_width = SCROLLBAR;
            }
            let own = &mut self.nodes[node];
            if let (Some(panel), Some(asked)) = (&mut own.panel, asked) {
                panel.asked = asked;
            }
            if own.style.text != style.text || own.style.ellipsis != style.ellipsis {
                let same_shape = same_shape(&own.style, &style);
                if let Some(text) = own.text.as_mut().filter(|_| !same_shape) {
                    text.forget();
                    let _ = self.placer.mark_dirty(own.place);
                }
            }
            if own.style.layout != style.layout {
                let _ = self.placer.set_style(own.place, style.layout.clone());
            }
            own.style = style;
            pending.extend(&own.children);
        }
    }

    fn place(&mut self, fonts: &mut Fonts) {
        let (nodes, scale) = (&mut self.nodes, self.scale);
        let space = taffy::Size {
            width: AvailableSpace::Definite(self.view.width),
            height: AvailableSpace::Definite(self.view.height),
        };
        let place = nodes[self.root].place;
        let placed = self.placer.compute_layout_with_measure(place, space, |inputs, _, node, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    let Some(&mut node) = node else {
                        return taffy::Size::ZERO;
                    };
                    let limit = known.width.map_or(available.width, AvailableSpace::Definite);
                    let size = measure(nodes, node, limit, scale, fonts);
                    // A part of a box that has less room than its padding is less than nothing.
                    taffy::Size {
                        width: known.width.unwrap_or(size.width).max(0.0),
                        height: known.height.unwrap_or(size.height).max(0.0),
                    }
                },
            )
        });
        if let Err(error) = placed {
            self.report(format!("could not place the interface: {error}"));
            return;
        }
        self.overlays.clear();
        let view = Rect::new(0.0, 0.0, self.view.width, self.view.height);
        self.position(self.root, Point::default(), view);
        // The ones with the same number stay in the order of the files.
        let nodes = &self.nodes;
        self.overlays.sort_by_key(|&node| nodes[node].layer);
    }

    fn position(&mut self, node: usize, origin: Point, clip: Rect) {
        let Ok(layout) = self.placer.layout(self.nodes[node].place).copied() else {
            return;
        };
        let view = self.view;
        let is_window = self.nodes[node].window_node == node && self.nodes[node].parent.is_some();
        let parent = self.nodes[node].parent;
        let mut layer = parent.map_or_else(Layer::default, |parent| self.nodes[parent].layer);
        let raise = self.nodes[node].style.z_index.max(0);
        // The windows of a raised place are one over the other, each with everything that is raised inside of it.
        let order = parent.filter(|&parent| is_window && raise == 0 && self.nodes[parent].style.z_index > 0);
        if let Some(parent) = order {
            layer.window = 1 + self.nodes[parent].children.iter().position(|&child| child == node).unwrap_or(0);
        } else if layer.window > 0 {
            layer.inside = layer.inside.saturating_add(raise);
        } else {
            layer.screen = layer.screen.saturating_add(raise);
        }
        let own = &mut self.nodes[node];
        own.layer = layer;
        own.raised = raise > 0 || order.is_some();
        let old_width = own.rect.width;
        let mut rect = Rect::new(
            origin.x + layout.location.x,
            origin.y + layout.location.y,
            layout.size.width,
            layout.size.height,
        );
        if let Some(Pin { at, above }) = own.pin {
            let y = if above { at.y - rect.height } else { at.y };
            rect.x = at.x.min(view.width - rect.width).max(0.0);
            rect.y = y.min(view.height - rect.height).max(0.0);
        }
        if own.offset != Point::default() {
            // A window always stays whole on the screen, also after the screen gets smaller.
            let x = (rect.x + own.offset.x).min(view.width - rect.width).max(0.0);
            let y = (rect.y + own.offset.y).min(view.height - rect.height).max(0.0);
            own.offset = Point { x: x - rect.x, y: y - rect.y };
            (rect.x, rect.y) = (x, y);
        }
        if let Some(panel) = &own.panel {
            let to = panel.corner.map_or(Point { x: rect.x, y: rect.y }, |corner| {
                let at = corner.point(rect, Rect::new(0.0, 0.0, view.width, view.height));
                Point { x: at.x.min(view.width - rect.width).max(0.0), y: at.y.min(view.height - rect.height).max(0.0) }
            });
            let at = panel.carried.or(panel.glide.as_ref().map(|glide| glide.point(to))).unwrap_or(to);
            (rect.x, rect.y) = (at.x, at.y);
        }
        let mut clip = clip;
        if own.style.z_index > 0 && !own.hidden {
            clip = Rect::new(0.0, 0.0, view.width, view.height);
            rect.y = rect.y.min(view.height - rect.height).max(0.0);
        }
        if own.raised && !own.hidden {
            self.overlays.push(node);
        }
        let own = &mut self.nodes[node];
        own.rect = rect;
        own.clip = clip;
        if own.style.layout.overflow.y != Overflow::Visible {
            clip = clip.intersect(&Rect::new(
                rect.x + layout.border.left,
                rect.y + layout.border.top + own.style.scroll_padding,
                rect.width - layout.border.left - layout.border.right - own.style.layout.scrollbar_width,
                rect.height - layout.border.top - layout.border.bottom - own.style.scroll_padding,
            ));
        }
        let children = own.children.clone();
        if own.style.layout.overflow.y == Overflow::Scroll && self.nodes[node].log.is_none() {
            let bottom = children
                .iter()
                .filter_map(|&child| self.placer.layout(self.nodes[child].place).ok())
                .map(|child| child.location.y + child.size.height + child.margin.bottom)
                .fold(0.0, f32::max);
            let content = bottom + layout.padding.bottom + layout.border.bottom;
            let range = content - rect.height;
            let own = &mut self.nodes[node];
            own.content = content;
            let range = if range > 0.5 { range } else { 0.0 };
            self.restyle |= (own.scroll_range > 0.0) != (range > 0.0);
            own.scroll_range = range;
            own.scroll = own.scroll.clamp(0.0, range);
        }
        if is_window && old_width != rect.width && self.library.sheet.has_containers() {
            self.restyle = true;
        }
        let origin = Point { x: rect.x, y: rect.y - self.nodes[node].scroll };
        for child in children {
            if !self.nodes[child].hidden {
                self.position(child, origin, clip);
            }
        }
    }

    /// How far each element was scrolled, by its order in the window.
    pub(super) fn scrolls(&self) -> Vec<(Rc<str>, usize, f32)> {
        let found = self.windows().into_iter().flat_map(|(name, window)| {
            let inside = self.nodes.alive().filter(move |&node| self.nodes[node].window_node == window).enumerate();
            inside.map(move |(order, node)| (name.clone(), order, self.nodes[node].scroll))
        });
        found.filter(|(_, _, scroll)| *scroll > 0.0).collect()
    }

    pub(super) fn restore_scrolls(&mut self, scrolls: &[(Rc<str>, usize, f32)]) {
        for (name, order, scroll) in scrolls {
            let Some((_, window)) = self.windows().into_iter().find(|(known, _)| known == name) else {
                continue;
            };
            let node = self.nodes.alive().filter(|&node| self.nodes[node].window_node == window).nth(*order);
            if let Some(node) = node {
                self.nodes[node].scroll = *scroll;
            }
        }
    }
}

/// Whether the letters stay the same: the color can change without measuring again.
fn same_shape(old: &Style, new: &Style) -> bool {
    let mut look = old.text.clone();
    look.color = new.text.color;
    look.outline = new.text.outline;
    // Having one hides the marks, which take room.
    if marks(old) == marks(new) {
        look.mark = new.text.mark;
    }
    look == new.text && old.ellipsis == new.ellipsis
}

fn marks(style: &Style) -> Marks {
    match style.text.mark.alpha {
        _ if style.text.has_colors => Marks::Colors,
        0 => Marks::None,
        _ => Marks::Stars,
    }
}

pub(super) fn text_style(style: &Style, scale: f32) -> TextStyle {
    TextStyle {
        families: style.text.families.clone(),
        size: style.text.size * scale,
        line_height: (style.text.line_height * scale).round(),
        weight: style.text.weight,
        wrap: style.text.wrap && !style.text.is_turned,
        ellipsis: style.ellipsis && !style.text.is_turned,
        marks: marks(style),
    }
}

/// Size of a text in interface pixels, when it has at most this width.
fn measure(nodes: &mut Nodes, node: usize, limit: AvailableSpace, scale: f32, fonts: &mut Fonts) -> Size {
    let own = &mut nodes[node];
    let style = text_style(&own.style, scale);
    if let Some(field) = &mut own.field {
        // What is typed never makes a field larger, unless it has lines.
        let height = match (limit, &mut own.text) {
            (AvailableSpace::Definite(width), Some(text)) if field.has_lines => {
                field.height(text, &own.style, fonts, (width, scale))
            }
            _ => own.style.text.line_height,
        };
        return Size { width: 0.0, height };
    }
    let Some(text) = &mut own.text else {
        return Size::default();
    };
    let is_turned = own.style.text.is_turned;
    let natural = *text.natural.get_or_insert_with(|| {
        let block = fonts.layout(&text.text, &style, None);
        let size = Size { width: block.width / scale, height: block.height / scale };
        if is_turned { Size { width: size.height, height: size.width } } else { size }
    });
    if is_turned {
        return natural;
    }
    let width = match limit {
        AvailableSpace::MaxContent => return natural,
        AvailableSpace::Definite(width) => width.max(0.0),
        AvailableSpace::MinContent if style.ellipsis => 0.0,
        AvailableSpace::MinContent if !style.wrap => return natural,
        AvailableSpace::MinContent => {
            let words = text.text.split_whitespace();
            words.map(|word| fonts.layout(word, &style, None).width / scale).fold(0.0, f32::max)
        }
    };
    if width >= natural.width {
        return natural;
    }
    if style.ellipsis || !style.wrap {
        return Size { width, height: natural.height };
    }
    let limit = text.break_at(width * scale);
    let block = fonts.layout(&text.text, &style, Some(limit));
    text.broke(limit, block.width);
    Size { width: block.width / scale, height: block.height / scale }
}
