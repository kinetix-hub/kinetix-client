// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::VecDeque;
use std::ops::{Index, IndexMut};
use std::rc::Rc;
use std::sync::Arc;

use kinetix_render::{Point, Rect, Sector, Size, TextBlock};
use taffy::NodeId;

use super::bars::Panel;
use super::field::Field;
use super::log::Log;
use crate::expression::Expression;
use crate::locale::Locale;
use crate::style::{Matched, Setter, State, Style, TextLook};
use crate::value::{Store, Value};

/// What an expression decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Text,
    Class,
    Style,
    Shown,
    Disabled,
    Checked,
    /// What a field has.
    Value,
    Secret,
    /// The most letters of a field.
    Most,
    /// A field that is only read.
    Fixed,
    /// What an empty field shows.
    Prompt,
    /// What the box beside the pointer says.
    Hint,
    /// Scrolls to the element when it becomes true.
    Reveal,
    /// What an `item` shows.
    Thing,
    /// Whether an `item` also shows what it is worth.
    Valued,
    /// Which square of its image is shown.
    Cell,
    /// The name of a `picture`.
    Drawn,
    /// The part of a ring that it is.
    Sector,
}

pub struct Binding {
    pub target: Target,
    pub value: Expression,
}

impl Target {
    /// The attribute it comes from.
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Class => "class",
            Self::Style => "style",
            Self::Shown => "if",
            Self::Disabled => "disabled",
            Self::Checked => "checked",
            Self::Value => "value",
            Self::Secret => "secret",
            Self::Most => "most",
            Self::Fixed => "fixed",
            Self::Prompt => "prompt",
            Self::Hint => "hint",
            Self::Reveal => "reveal",
            Self::Thing | Self::Drawn => "of",
            Self::Valued => "valued",
            Self::Cell => "cell",
            Self::Sector => "sector",
        }
    }
}

/// The least and the most a number can be: `limits="0 100"`. They can come from the data: `limits="1 {item.count}"`.
#[derive(Clone)]
pub struct Limits(Expression);

impl Default for Limits {
    fn default() -> Self {
        Self(Expression::Literal(Value::Text("0 100".into())))
    }
}

impl Limits {
    pub fn new(value: Expression) -> Result<Self, String> {
        let mut is_fixed = true;
        value.paths(&mut |_| is_fixed = false);
        let limits = Self(value);
        if is_fixed && limits.parse(&Store::default(), &Locale::default()).is_none() {
            return Err("write the limits as '0 100'".into());
        }
        Ok(limits)
    }

    fn parse(&self, store: &Store, locale: &Locale) -> Option<(f64, f64)> {
        let text = self.0.evaluate(store, locale).to_string();
        let (least, most) = text.split_once(' ')?;
        let (least, most) = (least.parse().ok()?, most.parse().ok()?);
        (least <= most).then_some((least, most))
    }

    /// Without data yet, nothing can be chosen.
    pub fn read(&self, store: &Store, locale: &Locale) -> (f64, f64) {
        self.parse(store, locale).unwrap_or_default()
    }
}

/// What is in front of what: first by where it is raised from the whole screen, then by the order of the windows of the
/// same place, and then by where it is raised inside its window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Layer {
    pub screen: i32,
    pub window: usize,
    pub inside: i32,
}

/// Where the player pointed when an element appeared, for the ones that appear there.
#[derive(Clone, Copy)]
pub struct Pin {
    pub at: Point,
    /// The element ends at the point instead of beginning there.
    pub above: bool,
}

/// What happens on a click or while dragging, without a script.
#[derive(Clone)]
pub enum Action {
    /// Turns a yes into a no.
    Toggle(String),
    Set(String, Expression),
    /// Adds to a number, staying between the limits.
    Step {
        path: String,
        by: f64,
        limits: Limits,
    },
    /// Follows the pointer; `grip` is the width of the handle.
    Slide {
        path: String,
        limits: Limits,
        grip: f32,
    },
    /// While it is held, the data has how far it was pulled up and where the pointer is.
    Pull(String),
    MoveWindow,
    /// Takes the panel to another place.
    Carry,
    /// Makes the panel higher or lower.
    Size,
    /// Shows only the title of the panel.
    Fold,
    CloseWindow,
}

impl Action {
    /// The attribute it comes from, and the data that it changes.
    pub fn changes(&self) -> Option<(&'static str, &str)> {
        match self {
            Self::Toggle(path) => Some(("toggle", path)),
            Self::Set(path, _) => Some(("set", path)),
            Self::Step { path, .. } => Some(("step", path)),
            Self::Slide { path, .. } => Some(("drag", path)),
            Self::Pull(path) => Some(("pull", path)),
            Self::MoveWindow | Self::Carry | Self::Size | Self::Fold | Self::CloseWindow => None,
        }
    }
}

/// A text and its letters, drawn again only when something about them changes.
#[derive(Default)]
pub struct TextBox {
    pub text: String,
    /// Size without a limit of width, in interface pixels.
    pub natural: Option<Size>,
    /// The last limits that broke it into lines, and how wide the lines were, in screen pixels.
    pub broken: VecDeque<(f32, f32)>,
    pub block: Option<TextBlock>,
    /// The width `block` was made for, in screen pixels. `None` when it was free.
    pub limit: Option<f32>,
}

impl TextBox {
    /// Where it is broken into lines in a place of this width, in screen pixels. A place as wide as lines that were
    /// measured gets them again, because their letters may not fit there by less than a pixel.
    pub fn break_at(&self, inside: f32) -> f32 {
        let same = self.broken.iter().find(|(_, width)| (inside - width).abs() <= 0.5);
        same.map_or(inside.ceil(), |&(limit, _)| limit)
    }

    /// Keeps few: the interface asks for the least width, for the place that there is and for the one that it gave.
    pub fn broke(&mut self, limit: f32, width: f32) {
        if !self.broken.iter().any(|&(known, _)| known == limit) {
            self.broken.truncate(3);
            self.broken.push_front((limit, width));
        }
    }

    pub fn forget(&mut self) {
        self.natural = None;
        self.broken.clear();
        self.block = None;
        self.limit = None;
    }
}

pub struct Node {
    pub alive: bool,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub tag: String,
    pub id: String,
    pub classes: Vec<String>,
    /// Classes that follow the data: `class="{skill.id}"`.
    pub bound_classes: Vec<String>,
    pub state: State,
    /// Name and element of the window it is in.
    pub window: Rc<str>,
    pub window_node: usize,
    /// Path of the item, when it is a copy made for a list.
    pub item: Option<String>,
    /// Where the data of this copy of a component is.
    pub local: Option<String>,
    pub bindings: Vec<Binding>,
    pub actions: Vec<Action>,
    /// Path made false by a click elsewhere.
    pub dismiss: Option<String>,
    pub inline: Vec<Setter>,
    /// File and line where it was written, or where its component was used.
    pub source: Option<(Arc<str>, u32)>,
    pub hidden: bool,
    /// It or something around it is off.
    pub off: bool,
    /// Lets clicks through where it has nothing: the screen itself and its areas.
    pub through: bool,
    pub style: Style,
    pub text: Option<TextBox>,
    /// Only for an `input`.
    pub field: Option<Field>,
    /// Only for `lines`.
    pub log: Option<Log>,
    /// Only for an `item`: where in the data is what it shows.
    pub thing: Option<String>,
    /// The thing is seen with the mark of what it is worth.
    pub is_valued: bool,
    /// How many times larger than its picture a thing may be drawn, if it fits.
    pub zoom: f32,
    /// Of a `picture`: which one of those that the client draws.
    pub drawn: Option<String>,
    /// Only for a `plot`: where in the data are its numbers, from 0 to 1.
    pub plot: Option<String>,
    /// Only for a window: nothing else answers while it is in front.
    pub modal: bool,
    /// Only for a window: the name of a modal one that lets the pointer reach this one.
    pub beside: String,
    /// Escape is for this window while it is in the front, also when nobody types in it.
    pub escapes: bool,
    /// The key Tab goes through its pages, also while the keyboard is of the game.
    pub has_pages: bool,
    /// Only for a window: opens where the pointer is, and closes with a press anywhere else.
    pub popup: bool,
    pub pin: Option<Pin>,
    /// Explains the element to who stops the pointer over it.
    pub hint: String,
    /// The explanation does not wait.
    pub hints_soon: bool,
    /// Keeps clicking while it is held.
    pub repeats: bool,
    /// Acts as soon as the pointer is over it with the button down.
    pub sweeps: bool,
    /// Painted before the world, which covers it.
    pub behind: bool,
    pub revealed: bool,
    /// Its image has many squares with the size of the element, and only this one is shown. `None` when it has one
    /// picture, and `Some(None)` when none of them is chosen.
    pub cell: Option<Option<u32>>,
    /// It is only a part of a ring around its middle: this one, when it is known.
    pub shaped: bool,
    pub sector: Option<Sector>,
    pub place: NodeId,
    /// Where it is, in interface pixels.
    pub rect: Rect,
    pub clip: Rect,
    pub scroll: f32,
    pub scroll_range: f32,
    /// Its `z-index` with the ones of what it is in, so that a part of a window never covers the window over it.
    pub layer: Layer,
    /// Painted after what is not, from the lowest layer to the highest.
    pub raised: bool,
    /// Height of everything inside, when it scrolls.
    pub content: f32,
    /// Only for what can be in a bar at the side of the game.
    pub panel: Option<Panel>,
    /// How far the player moved the window.
    pub offset: Point,
}

impl Node {
    pub fn new(tag: &str, place: NodeId) -> Self {
        Self {
            alive: true,
            parent: None,
            children: Vec::new(),
            tag: tag.to_owned(),
            id: String::new(),
            classes: Vec::new(),
            bound_classes: Vec::new(),
            state: State::NONE,
            window: "".into(),
            window_node: 0,
            item: None,
            local: None,
            bindings: Vec::new(),
            actions: Vec::new(),
            dismiss: None,
            inline: Vec::new(),
            source: None,
            hidden: false,
            off: false,
            through: false,
            style: Style::inheriting(&TextLook::default()),
            text: None,
            field: None,
            log: None,
            thing: None,
            is_valued: false,
            zoom: 1.0,
            drawn: None,
            plot: None,
            modal: false,
            beside: String::new(),
            escapes: false,
            has_pages: false,
            popup: false,
            pin: None,
            hint: String::new(),
            hints_soon: false,
            repeats: false,
            sweeps: false,
            behind: false,
            revealed: false,
            cell: None,
            shaped: false,
            sector: None,
            place,
            rect: Rect::default(),
            clip: Rect::default(),
            scroll: 0.0,
            scroll_range: 0.0,
            layer: Layer::default(),
            raised: false,
            content: 0.0,
            panel: None,
            offset: Point::default(),
        }
    }

    /// Out of its place, over all the others.
    pub fn is_carried(&self) -> bool {
        self.panel.as_ref().is_some_and(|panel| panel.carried.is_some() || panel.glide.is_some())
    }

    pub fn is_gliding(&self) -> bool {
        self.panel.as_ref().is_some_and(|panel| panel.glide.is_some())
    }
}

/// Elements by number. The number of a removed one is used again.
#[derive(Default)]
pub struct Nodes {
    list: Vec<Node>,
    free: Vec<usize>,
}

impl Index<usize> for Nodes {
    type Output = Node;

    #[expect(clippy::indexing_slicing, reason = "numbers only come from `insert`, and the list never shrinks")]
    fn index(&self, node: usize) -> &Node {
        &self.list[node]
    }
}

impl IndexMut<usize> for Nodes {
    #[expect(clippy::indexing_slicing, reason = "numbers only come from `insert`, and the list never shrinks")]
    fn index_mut(&mut self, node: usize) -> &mut Node {
        &mut self.list[node]
    }
}

impl Nodes {
    pub fn next(&self) -> usize {
        self.free.last().copied().unwrap_or(self.list.len())
    }

    pub fn insert(&mut self, node: Node) -> usize {
        match self.free.pop() {
            Some(number) => {
                self[number] = node;
                number
            }
            None => {
                self.list.push(node);
                self.list.len() - 1
            }
        }
    }

    pub fn free(&mut self, node: usize) {
        self[node].alive = false;
        self[node].bindings.clear();
        self[node].actions.clear();
        self[node].text = None;
        self[node].field = None;
        self[node].log = None;
        self[node].panel = None;
        self.free.push(node);
    }

    pub fn alive(&self) -> impl Iterator<Item = usize> {
        self.list.iter().enumerate().filter(|(_, node)| node.alive).map(|(number, _)| number)
    }

    pub fn texts_mut(&mut self) -> impl Iterator<Item = &mut TextBox> {
        self.list.iter_mut().filter_map(|node| node.text.as_mut())
    }

    pub fn logs_mut(&mut self) -> impl Iterator<Item = &mut Log> {
        self.list.iter_mut().filter_map(|node| node.log.as_mut())
    }

    /// The element and each one around it, outwards.
    pub fn above(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(node), |&node| self[node].parent)
    }

    pub fn element(&self, node: usize) -> Element<'_> {
        Element { nodes: self, node }
    }
}

/// An element as selectors see it.
#[derive(Clone, Copy)]
pub struct Element<'a> {
    nodes: &'a Nodes,
    node: usize,
}

impl Matched for Element<'_> {
    fn tag(&self) -> &str {
        &self.nodes[self.node].tag
    }

    fn id(&self) -> &str {
        &self.nodes[self.node].id
    }

    fn has_class(&self, class: &str) -> bool {
        let node = &self.nodes[self.node];
        node.classes.iter().chain(&node.bound_classes).any(|own| own == class)
    }

    fn state(&self) -> State {
        let node = &self.nodes[self.node];
        let mut state = node.state;
        if node.off {
            state.set(State::DISABLED, true);
        }
        state
    }

    fn parent(&self) -> Option<Self> {
        self.nodes[self.node].parent.map(|node| Self { nodes: self.nodes, node })
    }
}

#[cfg(test)]
mod tests {
    use super::TextBox;

    #[test]
    fn a_text_measured_again_in_its_own_width_keeps_its_lines() {
        let mut text = TextBox::default();
        assert_eq!(text.break_at(25.4), 26.0);
        // The place that there is, and then the width that the lines had in it.
        text.broke(30.0, 26.0);
        assert_eq!(text.break_at(26.0), 30.0);
        text.broke(text.break_at(26.0), 26.0);
        text.broke(20.0, 19.0);
        assert_eq!((text.break_at(25.6), text.break_at(19.0), text.break_at(40.0)), (30.0, 20.0, 40.0));
        (0..9_u8).for_each(|other| text.broke(100.0 + f32::from(other), 90.0));
        assert_eq!(text.broken.len(), 4);
        text.forget();
        assert_eq!(text.break_at(26.0), 26.0);
    }
}
