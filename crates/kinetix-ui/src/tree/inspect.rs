// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Tells who makes a window what an element is, where it was written, which data it follows and why it looks as it does.
//! The answer is data too, at `inspector`, and the window that shows it is made as any other.

use std::rc::Rc;

use kinetix_render::{Color, Rect};

use super::Interface;
use super::copies::file_name;
use super::node::Node;
use super::paint::Canvas;
use crate::style::STATES;
use crate::value::Value;

/// The window that shows it. It always answers, even with a modal window open, and never looks at itself.
pub(super) const WINDOW: &str = "inspector";
const CHOOSING: &str = "inspector.choosing";
const WANTED: &str = "inspector.wanted";
const ELEMENT: &str = "inspector.element";
/// What a text takes from the element around it.
const INHERITED: [&str; 10] = [
    "color",
    "text-outline",
    "text-mark",
    "font-family",
    "font-size",
    "line-height",
    "font-weight",
    "text-align",
    "white-space",
    "writing-mode",
];
const MOST_LETTERS: usize = 80;
const MOST_INSIDE: usize = 30;
const EDGE: f32 = 1.0;

#[derive(Default)]
pub(super) struct Inspector {
    is_open: bool,
    /// The next press chooses instead of doing what the element does.
    choosing: bool,
    chosen: Option<usize>,
    /// Where the chosen one was before the files were read again: its window, and which child of which.
    lost: Option<(Rc<str>, Vec<usize>)>,
}

impl Interface {
    /// Whether a press here only chooses the element.
    pub(super) fn chooses(&mut self) -> bool {
        if !self.inspector.choosing || self.is_over(WINDOW) {
            return false;
        }
        // With nothing there, it goes on looking.
        if self.pointer.hover.is_none() {
            return true;
        }
        self.inspector.chosen = self.pointer.hover;
        self.inspector.choosing = false;
        self.store.borrow_mut().set(CHOOSING, Value::Bool(false));
        true
    }

    pub(super) fn is_inspector(&self, node: usize) -> bool {
        &*self.nodes[node].window == WINDOW
    }

    /// The elements are about to be made again.
    pub(super) fn keep_chosen(&mut self) {
        let Some(chosen) = self.inspector.chosen.take().filter(|&node| self.nodes[node].alive) else { return };
        let window = self.nodes[chosen].window_node;
        let mut way: Vec<usize> = Vec::new();
        for node in self.nodes.above(chosen).take_while(|&node| node != window) {
            let around = self.nodes[node].parent.map(|parent| &self.nodes[parent].children);
            way.push(around.and_then(|children| children.iter().position(|&child| child == node)).unwrap_or(0));
        }
        way.reverse();
        self.inspector.lost = Some((self.nodes[chosen].window.clone(), way));
    }

    fn find_again(&mut self) {
        let Some((window, way)) = self.inspector.lost.take() else { return };
        let Some((_, mut node)) = self.windows().into_iter().find(|(name, _)| *name == window) else { return };
        for index in way {
            let Some(&child) = self.nodes[node].children.get(index) else { break };
            node = child;
        }
        self.inspector.chosen = Some(node);
    }

    /// Brings what is said about the element up to date. Returns whether something changed.
    pub fn inspect(&mut self) -> bool {
        let is_open = self.is_open(WINDOW);
        if !is_open && !self.inspector.is_open {
            return false;
        }
        if is_open != self.inspector.is_open {
            self.inspector = Inspector { is_open, choosing: is_open, ..Inspector::default() };
            let mut store = self.store.borrow_mut();
            store.set(CHOOSING, Value::Bool(is_open));
            store.set(WANTED, Value::Nil);
            store.set(ELEMENT, Value::Nil);
            self.repaint = true;
            return true;
        }
        self.find_again();
        let before = self.inspector.chosen;
        self.inspector.choosing = self.store.borrow().get(CHOOSING).is_some_and(Value::is_true);
        let wanted = self.store.borrow().get(WANTED).and_then(Value::number);
        if let Some(wanted) = wanted {
            self.inspector.choosing = false;
            self.inspector.chosen = self.nodes.alive().find(|&node| node as f64 == wanted);
        } else if self.inspector.choosing && !self.is_over(WINDOW) && self.pointer.hover.is_some() {
            self.inspector.chosen = self.pointer.hover;
        }
        self.inspector.chosen = self.inspector.chosen.filter(|&node| self.nodes[node].alive);
        let element = self.inspector.chosen.map_or(Value::Nil, |node| self.describe(node));
        let mut store = self.store.borrow_mut();
        let is_new = before != self.inspector.chosen || wanted.is_some() || store.get(ELEMENT) != Some(&element);
        if is_new {
            store.set(WANTED, Value::Nil);
            store.set(CHOOSING, Value::Bool(self.inspector.choosing));
            store.set(ELEMENT, element);
            self.repaint = true;
        }
        is_new
    }

    fn describe(&self, node: usize) -> Value {
        let own = &self.nodes[node];
        let window = self.nodes[own.window_node].rect;
        let round = |number: f32| (f64::from(number) * 10.0).round() / 10.0;
        let states = STATES.iter().filter(|(_, state)| own.state.has(*state)).map(|(name, _)| *name);
        let component = self.library.components.get(&own.tag).map(|component| &component.body);
        let mut above: Vec<_> = self.nodes.above(node).filter(|&node| self.nodes[node].source.is_some()).collect();
        above.reverse();
        let inside = own.children.iter().copied().filter(|&child| self.nodes[child].source.is_some());
        let link = |node: usize| map([("name", text(name(&self.nodes[node]))), ("number", Value::Number(node as f64))]);
        map([
            ("name", text(name(own))),
            ("number", Value::Number(node as f64)),
            ("window", text(&*own.window)),
            ("source", own.source.as_ref().map_or(Value::Nil, |(file, line)| text(format!("{file}:{line}")))),
            ("component", component.map_or(Value::Nil, |body| text(format!("{}:{}", body.file, body.line)))),
            ("addon", self.library.owner(file_name(&own.window)).map_or(Value::Nil, |owner| text(&owner.id))),
            ("width", Value::Number(round(own.rect.width))),
            ("height", Value::Number(round(own.rect.height))),
            ("x", Value::Number(round(own.rect.x - window.x))),
            ("y", Value::Number(round(own.rect.y - window.y))),
            ("states", text(states.collect::<Vec<_>>().join(" "))),
            ("data", some(self.data_of(node))),
            ("above", some(above.into_iter().map(link).collect())),
            ("inside", some(inside.take(MOST_INSIDE).map(link).collect())),
            ("rules", some(self.rules_of(node))),
        ])
    }

    /// Each attribute that follows or changes the data, with what the data has now.
    fn data_of(&self, node: usize) -> Vec<Value> {
        let own = &self.nodes[node];
        let store = self.store.borrow();
        // What shows dots on the screen is not written here either.
        let is_covered = own.field.as_ref().is_some_and(|field| field.secret);
        let line = |name: &str, path: &str| {
            let value = match store.get(path) {
                None | Some(Value::Nil) => "-".to_owned(),
                Some(_) if is_covered || path.split('.').next() == Some("secret") => "***".to_owned(),
                Some(value) => cut(&value.to_string()),
            };
            // Of a copy of a component: the number of the copy says nothing.
            let path = match path.strip_prefix('$').and_then(|path| path.split_once('.')) {
                Some((_, name)) => format!("local {name}"),
                None => path.to_owned(),
            };
            map([("name", text(name)), ("path", text(path)), ("value", text(value))])
        };
        let mut data = Vec::new();
        for binding in &own.bindings {
            binding.value.paths(&mut |path| data.push(line(binding.target.name(), path)));
        }
        data.extend(own.actions.iter().filter_map(|action| action.changes()).map(|(name, path)| line(name, path)));
        data.extend(own.log.iter().map(|log| line("of", &log.path)));
        data.extend(own.item.iter().map(|path| line("for", path)));
        data
    }

    /// The styles, the strongest first. What another one replaced is marked.
    fn rules_of(&self, node: usize) -> Vec<Value> {
        let mut given: Vec<String> = Vec::new();
        let mut rules = Vec::new();
        for around in self.nodes.above(node) {
            let own = &self.nodes[around];
            let is_own = around == node;
            let mut line = |selector: &str, place: String, values: Vec<(&str, &str)>| {
                let mut shown = Vec::new();
                for (name, value) in values {
                    if !is_own && !INHERITED.contains(&name) {
                        continue;
                    }
                    let is_used = !given.iter().any(|stronger| replaces(stronger, name));
                    // Of the elements around, only what gets here.
                    if is_own || is_used {
                        let parts = [("name", text(name)), ("value", text(cut(value))), ("used", Value::Bool(is_used))];
                        shown.push((name.to_owned(), map(parts)));
                    }
                }
                given.extend(shown.iter().map(|(name, _)| name.clone()));
                if !shown.is_empty() {
                    let from = if is_own { Value::Nil } else { text(name(own)) };
                    let values = shown.into_iter().rev().map(|(_, value)| value).collect();
                    let parts = [("selector", text(selector)), ("place", text(place)), ("from", from)];
                    rules.push(map(parts.into_iter().chain([("values", Value::List(values))])));
                }
            };
            let store = self.store.borrow();
            for binding in own.bindings.iter().filter(|binding| binding.target.name() == "style") {
                let written = binding.value.evaluate(&store, &self.locale).to_string();
                let values = written.split(';').rev().filter_map(|part| part.split_once(':'));
                let place = own.source.as_ref().map(|(file, line)| format!("{file}:{line}")).unwrap_or_default();
                line("style", place, values.map(|(name, value)| (name.trim(), value.trim())).collect());
            }
            let words = [&own.tag, &own.id].into_iter().chain(&own.classes).chain(&own.bound_classes);
            let width = self.width_around(around);
            let words = words.map(String::as_str);
            let found = self.library.sheet.origins(self.nodes.element(around), words, file_name(&own.window), width);
            for (selector, origin) in found.into_iter().rev() {
                let values = origin.values.iter().rev().map(|(name, value, _)| (name.as_str(), value.as_str()));
                line(selector, format!("{}:{}", origin.file, origin.line), values.collect());
            }
        }
        rules
    }

    /// Shows which element it is.
    pub(super) fn paint_chosen(&self, canvas: &mut Canvas<'_>) {
        let Some(node) = self.inspector.chosen.filter(|_| self.inspector.is_open) else { return };
        let area = self.nodes[node].rect.to_pixels(self.scale);
        let color = |name| self.color(name).unwrap_or(Color::WHITE);
        let (line, inside) = (color("--inspector-line"), color("--inspector-area"));
        canvas.list.solid(area, inside);
        for edge in [
            Rect::new(area.x, area.y, area.width, EDGE),
            Rect::new(area.x, area.bottom() - EDGE, area.width, EDGE),
            Rect::new(area.x, area.y, EDGE, area.height),
            Rect::new(area.right() - EDGE, area.y, EDGE, area.height),
        ] {
            canvas.list.solid(edge, line);
        }
    }
}

/// Whether the first makes the second useless: the same property, or `margin` over `margin-left`.
fn replaces(stronger: &str, name: &str) -> bool {
    name.strip_prefix(stronger).is_some_and(|rest| rest.is_empty() || (rest.starts_with('-') && stronger == "margin"))
}

/// As it would be in a style: `button#ok.wide`.
fn name(node: &Node) -> String {
    let id = if node.id.is_empty() { String::new() } else { format!("#{}", node.id) };
    let classes = node.classes.iter().chain(&node.bound_classes);
    format!("{}{id}{}", node.tag, classes.map(|class| format!(".{class}")).collect::<String>())
}

fn cut(value: &str) -> String {
    let mut letters = value.chars();
    let start: String = letters.by_ref().take(MOST_LETTERS).collect();
    if letters.next().is_some() { start + "..." } else { start }
}

fn text(text: impl Into<String>) -> Value {
    Value::Text(text.into())
}

fn some(list: Vec<Value>) -> Value {
    if list.is_empty() { Value::Nil } else { Value::List(list) }
}

fn map(parts: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Map(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_covers_it_replaces_a_property() {
        assert!(replaces("margin", "margin-left") && replaces("color", "color"));
        // `flex` does not say the direction, and an image of the border has nothing to do with its color.
        assert!(!replaces("flex", "flex-direction") && !replaces("margin-left", "margin"));
        assert_eq!(cut(&"a".repeat(200)).len(), MOST_LETTERS + 3);
    }
}
