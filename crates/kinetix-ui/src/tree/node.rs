// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::ops::{Index, IndexMut};
use std::rc::Rc;

use kinetix_render::{Point, Rect, Size, TextBlock};
use taffy::NodeId;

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
    /// What an empty field shows.
    Prompt,
    /// What the box beside the pointer says.
    Hint,
    /// Scrolls to the element when it becomes true.
    Reveal,
}

pub struct Binding {
    pub target: Target,
    pub value: Expression,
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
    CloseWindow,
}

/// A text and its letters, drawn again only when something about them changes.
#[derive(Default)]
pub struct TextBox {
    pub text: String,
    /// Size without a limit of width, in interface pixels.
    pub natural: Option<Size>,
    pub block: Option<TextBlock>,
    /// The width `block` was made for, in screen pixels. `None` when it was free.
    pub limit: Option<f32>,
}

impl TextBox {
    pub fn forget(&mut self) {
        self.natural = None;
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
    pub hidden: bool,
    /// Lets clicks through where it has nothing: the screen itself and its areas.
    pub through: bool,
    pub style: Style,
    pub text: Option<TextBox>,
    /// Only for an `input`.
    pub field: Option<Field>,
    /// Only for `lines`.
    pub log: Option<Log>,
    /// Only for a window: nothing else answers while it is in front.
    pub modal: bool,
    /// Only for a window: opens where the pointer is, and closes with a press anywhere else.
    pub popup: bool,
    pub pin: Option<Pin>,
    /// Explains the element to who stops the pointer over it.
    pub hint: String,
    /// The explanation does not wait.
    pub hints_soon: bool,
    /// Keeps clicking while it is held.
    pub repeats: bool,
    /// Painted before the world, which covers it.
    pub behind: bool,
    pub revealed: bool,
    pub place: NodeId,
    /// Where it is, in interface pixels.
    pub rect: Rect,
    pub clip: Rect,
    pub scroll: f32,
    pub scroll_range: f32,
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
            hidden: false,
            through: false,
            style: Style::inheriting(&TextLook::default()),
            text: None,
            field: None,
            log: None,
            modal: false,
            popup: false,
            pin: None,
            hint: String::new(),
            hints_soon: false,
            repeats: false,
            behind: false,
            revealed: false,
            place,
            rect: Rect::default(),
            clip: Rect::default(),
            scroll: 0.0,
            scroll_range: 0.0,
            offset: Point::default(),
        }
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
        self.nodes[self.node].state
    }

    fn parent(&self) -> Option<Self> {
        self.nodes[self.node].parent.map(|node| Self { nodes: self.nodes, node })
    }
}
