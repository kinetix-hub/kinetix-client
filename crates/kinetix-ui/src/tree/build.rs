// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::Interface;
use super::bars::Side;
use super::copies::file_name;
use super::field::{Field, MOST_LETTERS};
use super::log::Log;
use super::node::{Node, Nodes, Pin, TextBox};
use crate::UiError;
use crate::error::unknown;
use crate::expression::{Expression, Scope};
use crate::library::Library;
use crate::markup::Element;
use crate::style::{State, declaration};
use crate::value::{Store, Value};

pub(super) const PLAIN_TAGS: [&str; 10] =
    ["box", "row", "column", "label", "input", "lines", "item", "picture", "plot", "slot"];
/// Where a window can open.
pub(super) const DOCKS: [&str; 7] = ["left", "top", "map", "bottom", "right", "pane", "center"];
/// Components inside components; one that contains itself would never end.
const DEEPEST: usize = 64;
/// Copies one list can put on the screen. Longer lists will create only the visible lines.
const MOST_COPIES: usize = 2000;

/// `for`: copies of an element, one for each item of a list.
pub struct Repeat {
    /// Hidden element after the last copy, which keeps the place while the list is empty.
    anchor: usize,
    list: String,
    name: String,
    template: Rc<Element>,
    scope: Scope,
    copies: Vec<usize>,
    depth: usize,
}

/// What goes in the place of `<slot/>`, with the names of where it was written.
struct Slot<'a> {
    children: &'a [Element],
    scope: &'a Scope,
    outer: Option<&'a Slot<'a>>,
}

struct Builder<'a> {
    scope: &'a Scope,
    slot: Option<&'a Slot<'a>>,
    depth: usize,
}

impl Interface {
    /// Starts again with the empty areas windows are put in.
    pub(super) fn build_screen(&mut self) {
        let classes = self.screen_classes();
        self.nodes = Nodes::default();
        self.focus = None;
        self.reveal = None;
        self.placer.clear();
        self.repeats.clear();
        self.overlays.clear();
        self.pointer = Default::default();
        self.hint = Default::default();
        self.root = self.insert("screen", None, None);
        self.nodes[self.root].classes = classes;
        self.areas.clear();
        // The center comes last, because it is over all the others.
        for (area, areas) in
            [("left", &[][..]), ("game", &["top", "map", "bottom"]), ("right", &[]), ("floating", &[]), ("center", &[])]
        {
            let node = self.insert_area(area, self.root);
            // The sides have bars, and those have the windows.
            if areas.is_empty() && !matches!(area, "left" | "right") {
                self.areas.push(node);
            }
            for area in areas {
                let node = self.insert_area(area, node);
                self.areas.push(node);
            }
        }
        self.nodes[self.root].through = true;
        self.build_bars();
        self.restyle = true;
        self.size_areas();
    }

    /// Gives an area of the screen a height, in interface pixels, instead of the one of the files.
    pub fn set_area_height(&mut self, area: &'static str, height: f32) {
        if self.heights.insert(area, height) != Some(height) {
            self.size_areas();
            self.restyle = true;
        }
    }

    fn size_areas(&mut self) {
        for (&area, height) in &self.heights {
            let style = declaration("height", &format!("{height}px"), &self.library.sheet.variables);
            let node = self.areas.iter().copied().find(|&node| self.nodes[node].id == area);
            if let (Some(node), Ok(style)) = (node, style) {
                self.nodes[node].inline = vec![style];
            }
        }
    }

    pub(super) fn insert_area(&mut self, name: &str, parent: usize) -> usize {
        let node = self.insert("area", Some(parent), None);
        name.clone_into(&mut self.nodes[node].id);
        self.nodes[node].through = true;
        node
    }

    /// They are of the client, not of the files, so they stay when the files are read again.
    fn screen_classes(&self) -> Vec<String> {
        let mut nodes = self.nodes.alive().filter(|&node| self.nodes[node].parent.is_none());
        nodes.next().map(|root| self.nodes[root].classes.clone()).unwrap_or_default()
    }

    pub(super) fn windows(&self) -> Vec<(Rc<str>, usize)> {
        let areas = self.areas.iter();
        areas
            .flat_map(|&area| &self.nodes[area].children)
            .map(|&node| (self.nodes[node].window.clone(), node))
            .collect()
    }

    /// Puts a window on the screen, or returns the one already there.
    pub fn open(&mut self, name: &str) -> Result<usize, Vec<UiError>> {
        if let Some((_, node)) = self.windows().into_iter().find(|(known, _)| &**known == name) {
            return Ok(node);
        }
        let library = self.library.clone();
        let Some(element) = library.windows.get(file_name(name)) else {
            let known = library.windows.keys().map(String::as_str);
            return Err(vec![UiError::new(&"windows".into(), 0, unknown("window", name, known))]);
        };
        // `dock` says in which area of the screen it opens; it is not part of how the window looks.
        let mut element = element.clone();
        let dock = element.attributes.iter().position(|attribute| attribute.name == "dock");
        let dock = dock.map(|index| element.attributes.remove(index).value);
        let area = match &dock {
            Some(Expression::Literal(Value::Text(area))) => area.as_str(),
            _ => "center",
        };
        if matches!(area, "top" | "bottom" | "pane") && library.owner(file_name(name)).is_some() {
            let reason = "an addon opens its windows at the sides, over the map or in the center";
            return Err(vec![UiError::new(&element.file, element.line, reason)]);
        }
        let side = [("left", Side::Left), ("right", Side::Right)].into_iter().find(|(name, _)| *name == area);
        let found = match side {
            Some((_, side)) => Some(self.area_for_panel(name, side)),
            None => self.areas.iter().copied().find(|&node| self.nodes[node].id == area),
        };
        let Some(area) = found else {
            return Err(vec![UiError::new(&element.file, element.line, unknown("dock", area, DOCKS))]);
        };
        let mut errors = Vec::new();
        let part = self.part_of(name, &mut element);
        let part = part.map_err(|reason| vec![UiError::new(&element.file, element.line, reason)])?;
        let (scope, path) = part.map_or((Scope::new(), None), |(scope, path)| (scope, Some(path)));
        let builder = Builder { scope: &scope, slot: None, depth: 0 };
        let before = self.nodes[area].children.len();
        self.build(&element, area, None, &builder, &mut errors);
        let Some(&node) = self.nodes[area].children.get(before) else {
            return Err(errors);
        };
        if !errors.is_empty() {
            self.remove(node);
            return Err(errors);
        }
        if let Some(path) = path {
            self.name_copy(name, path, node);
        }
        if side.is_some() {
            self.start_panel(node);
        }
        if self.nodes[node].popup {
            self.nodes[node].pin = Some(Pin { at: self.pointer.place(), above: false });
        }
        self.restyle = true;
        self.focus_front();
        self.focus_main(node);
        self.emit("open", node);
        self.remember_opened(node);
        Ok(node)
    }

    pub(super) fn insert(&mut self, tag: &str, parent: Option<usize>, before: Option<usize>) -> usize {
        let number = self.nodes.next();
        // The library only fails for elements that do not exist, and these were just made.
        let place = self.placer.new_leaf_with_context(taffy::Style::default(), number);
        let mut node = Node::new(tag, place.unwrap_or(taffy::NodeId::new(0)));
        node.parent = parent;
        if let Some(parent) = parent {
            let window = if parent == self.root || matches!(self.nodes[parent].tag.as_str(), "area" | "sidebar") {
                None
            } else {
                Some((self.nodes[parent].window.clone(), self.nodes[parent].window_node))
            };
            (node.window, node.window_node) = window.unwrap_or(("".into(), number));
        }
        self.nodes.insert(node);
        if let Some(parent) = parent {
            let siblings = &mut self.nodes[parent].children;
            let index = before.and_then(|before| siblings.iter().position(|&node| node == before));
            siblings.insert(index.unwrap_or(siblings.len()), number);
            self.place_children(parent);
        }
        number
    }

    pub(super) fn place_children(&mut self, parent: usize) {
        let places: Vec<_> = self.nodes[parent].children.iter().map(|&node| self.nodes[node].place).collect();
        let _ = self.placer.set_children(self.nodes[parent].place, &places);
    }

    pub(super) fn remove(&mut self, node: usize) {
        if let Some(parent) = self.nodes[node].parent {
            self.nodes[parent].children.retain(|&child| child != node);
            self.place_children(parent);
        }
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            pending.append(&mut self.nodes[node].children);
            if let Some(local) = self.nodes[node].local.take() {
                self.store.borrow_mut().remove(&local);
            }
            let _ = self.placer.remove(self.nodes[node].place);
            self.nodes.free(node);
        }
        let nodes = &self.nodes;
        self.repeats.retain(|repeat| nodes[repeat.anchor].alive);
        self.pointer.forget_removed(nodes);
        self.events.retain(|event| nodes[event.node].alive);
        self.overlays.retain(|&node| nodes[node].alive);
        self.focus = self.focus.filter(|&node| nodes[node].alive);
        self.reveal = self.reveal.filter(|&node| nodes[node].alive);
    }

    fn build(
        &mut self,
        element: &Element,
        parent: usize,
        before: Option<usize>,
        builder: &Builder<'_>,
        errors: &mut Vec<UiError>,
    ) {
        let failed = |message: String| UiError::new(&element.file, element.line, message);
        if builder.depth > DEEPEST {
            errors.push(failed(format!("'{}' has too many components inside each other", element.tag)));
            return;
        }
        if element.repeat.is_some() {
            if let Err(reason) = self.build_repeat(element, parent, builder, errors) {
                errors.push(failed(reason));
            }
            return;
        }
        if element.tag == "slot" {
            let Some(slot) = builder.slot else {
                errors.push(failed("a slot only exists inside a component, and not inside a 'for'".into()));
                return;
            };
            let inner = Builder { scope: slot.scope, slot: slot.outer, depth: builder.depth + 1 };
            slot.children.iter().for_each(|child| self.build(child, parent, None, &inner, errors));
            return;
        }
        let library = self.library.clone();
        let Some(component) = library.components.get(&element.tag) else {
            if !PLAIN_TAGS.contains(&element.tag.as_str()) {
                let known = library.components.keys().map(String::as_str).chain(PLAIN_TAGS);
                errors.push(failed(unknown("tag", &element.tag, known)));
                return;
            }
            let node = self.insert(&element.tag, Some(parent), before);
            self.nodes[node].source = Some((element.file.clone(), element.line));
            self.name(node, element);
            self.read_attributes(node, element, &element.attributes, builder.scope, errors);
            let inner = Builder { depth: builder.depth + 1, ..*builder };
            element.children.iter().for_each(|child| self.build(child, node, None, &inner, errors));
            return;
        };

        let node = self.insert(&element.tag, Some(parent), before);
        self.nodes[node].source = Some((element.file.clone(), element.line));
        self.name(node, element);
        let mut scope = Scope::new();
        let (given, own): (Vec<_>, Vec<_>) =
            element.attributes.iter().cloned().partition(|attribute| component.props.contains(&attribute.name));
        for prop in &component.props {
            let value = given.iter().find(|attribute| attribute.name == *prop);
            let value = value.map_or(Ok(Expression::Literal(Value::Nil)), |attribute| {
                self.meaning(node, "", &attribute.value, builder.scope)
                    .map_err(|reason| UiError::new(&element.file, attribute.line, reason))
            });
            match value {
                Ok(value) => scope.push((prop.clone(), value)),
                Err(error) => errors.push(error),
            }
        }
        if !component.locals.is_empty() {
            self.copies += 1;
            let local = format!("${}", self.copies);
            for (name, value) in &component.locals {
                let path = format!("{local}.{name}");
                self.store.borrow_mut().set(&path, value.clone());
                scope.push((name.clone(), Expression::Path(path)));
            }
            self.nodes[node].local = Some(local);
        }
        self.name(node, &component.body);
        self.read_attributes(node, &component.body, &component.body.attributes, &scope, errors);
        self.read_attributes(node, element, &own, builder.scope, errors);
        let slot = Slot { children: &element.children, scope: builder.scope, outer: builder.slot };
        let inner = Builder { scope: &scope, slot: Some(&slot), depth: builder.depth + 1 };
        component.body.children.iter().for_each(|child| self.build(child, node, None, &inner, errors));
    }

    /// What an attribute says, with its names replaced. In the window of an addon, only what it can use.
    pub(super) fn meaning(
        &self,
        node: usize,
        attribute: &str,
        value: &Expression,
        scope: &Scope,
    ) -> Result<Expression, String> {
        let value = value.resolve(scope)?;
        match self.library.owner(file_name(&self.nodes[node].window)) {
            Some(owner) => owner.allow(attribute, value),
            None => Ok(value),
        }
    }

    fn name(&mut self, node: usize, element: &Element) {
        if self.nodes[node].window_node == node && self.nodes[node].window.is_empty() {
            self.nodes[node].window = element.id.as_str().into();
        }
        if !element.id.is_empty() {
            self.nodes[node].id.clone_from(&element.id);
        }
        self.nodes[node].classes.extend(element.classes.iter().cloned());
        if element.tag == "label" || element.tag == "input" {
            self.nodes[node].text = Some(TextBox::default());
        }
        if element.tag == "lines" {
            self.nodes[node].log = Some(Log::default());
        }
        if element.tag == "input" {
            self.nodes[node].field = Some(Field { most: MOST_LETTERS, ..Field::default() });
        }
    }

    fn build_repeat(
        &mut self,
        element: &Element,
        parent: usize,
        builder: &Builder<'_>,
        errors: &mut Vec<UiError>,
    ) -> Result<(), String> {
        let Some((name, list)) = &element.repeat else {
            return Ok(());
        };
        let list = match self.meaning(parent, "", list, builder.scope)? {
            Expression::Path(list) => list,
            // A component that was not given a list shows none.
            Expression::Literal(Value::Nil) => return Ok(()),
            _ => return Err("'for' needs the path of a list".into()),
        };
        let anchor = self.insert("box", Some(parent), None);
        self.nodes[anchor].hidden = true;
        let mut template = element.clone();
        template.repeat = None;
        let repeat = Repeat {
            anchor,
            list,
            name: name.clone(),
            template: Rc::new(template),
            scope: builder.scope.clone(),
            copies: Vec::new(),
            depth: builder.depth + 1,
        };
        self.repeats.push(repeat);
        self.fill(anchor, errors);
        Ok(())
    }

    /// Makes the number of copies match the list. What each copy shows follows its own data.
    fn fill(&mut self, anchor: usize, errors: &mut Vec<UiError>) {
        let Some(index) = self.repeats.iter().position(|repeat| repeat.anchor == anchor) else {
            return;
        };
        let Some(repeat) = self.repeats.get_mut(index) else {
            return;
        };
        let count = match self.store.borrow().get(&repeat.list) {
            Some(Value::List(list)) => list.len().min(MOST_COPIES),
            _ => usize::from(self.checking),
        };
        let (template, list, name) = (repeat.template.clone(), repeat.list.clone(), repeat.name.clone());
        let (mut scope, depth) = (repeat.scope.clone(), repeat.depth);
        let mut copies = std::mem::take(&mut repeat.copies);
        let Some(parent) = self.nodes[anchor].parent else {
            return;
        };
        for number in copies.len()..count {
            let path = format!("{list}.{number}");
            scope.push((name.clone(), Expression::Path(path.clone())));
            let builder = Builder { scope: &scope, slot: None, depth };
            self.build(&template, parent, Some(anchor), &builder, errors);
            scope.pop();
            let siblings = &self.nodes[parent].children;
            let made =
                siblings.iter().position(|&node| node == anchor).and_then(|index| siblings.get(index.checked_sub(1)?));
            let Some(&copy) = made else { break };
            self.nodes[copy].item = Some(path);
            self.nodes[copy].state.set(State::EVEN, number % 2 == 1);
            copies.push(copy);
        }
        for copy in copies.split_off(count.min(copies.len())) {
            self.remove(copy);
        }
        if let Some(repeat) = self.repeats.iter_mut().find(|repeat| repeat.anchor == anchor) {
            repeat.copies = copies;
        }
    }

    /// Updates the lists that a change can have made longer or shorter.
    pub(super) fn refill(&mut self, changed: impl Fn(&str) -> bool) {
        let anchors: Vec<_> =
            self.repeats.iter().filter(|repeat| changed(&repeat.list)).map(|repeat| repeat.anchor).collect();
        let mut errors = Vec::new();
        for anchor in anchors {
            if self.nodes[anchor].alive {
                self.fill(anchor, &mut errors);
            }
        }
        errors.iter().for_each(|error| self.report(error.to_string()));
    }
}

pub(super) fn check(library: &Arc<Library>, is_new: impl Fn(&str) -> bool, errors: &mut Vec<UiError>) {
    let base = library.locale("en");
    let bodies = library.components.iter().filter(|(name, _)| is_new(name)).map(|(_, component)| &component.body);
    let windows = library.windows.iter().filter(|(name, _)| is_new(name)).map(|(_, window)| window);
    let mut pending: Vec<&Element> = windows.chain(bodies).collect();
    while let Some(element) = pending.pop() {
        pending.extend(&element.children);
        for attribute in &element.attributes {
            attribute.value.text_keys(&mut |key| {
                if !base.has(key) {
                    errors.push(UiError::new(
                        &element.file,
                        attribute.line,
                        format!("the text '{key}' does not exist"),
                    ));
                }
            });
        }
    }
    let mut interface = Interface::new(library.clone(), Rc::new(RefCell::new(Store::default())), "en");
    interface.checking = true;
    for name in library.windows.keys().filter(|name| is_new(name)) {
        errors.extend(interface.open(name).err().into_iter().flatten());
        interface.close(name);
    }
}
