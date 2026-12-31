// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The elements on the screen: built from the markup, tied to the data, placed, painted and clicked.

mod attributes;
mod build;
mod field;
mod hint;
mod input;
mod log;
mod node;
mod paint;
mod update;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use kinetix_render::{Color, Rect, Size};
use taffy::TaffyTree;

use crate::library::Library;
use crate::locale::Locale;
use crate::style::{Selector, Token, read_tokens};
use crate::value::{Store, Value};
use crate::{UiError, tree::build::Repeat};
pub use field::{Key, Keyboard};
use hint::Hint;
use input::Pointer;
use node::Nodes;

/// Mistakes found while running are kept up to this many, each once.
const MOST_PROBLEMS: usize = 50;

/// Everything a script can wait for. `submit` and `cancel` are the keys Enter and Escape. `next` and `previous` are Tab
/// in the main field, where the arrows only give `up` and `down` with Shift.
pub const EVENTS: [&str; 11] =
    ["click", "double-click", "right-click", "change", "open", "submit", "cancel", "up", "down", "next", "previous"];

/// Something the player did, for the script of the window.
#[derive(Debug, Clone)]
pub struct Event {
    /// One of `EVENTS`.
    pub name: &'static str,
    pub window: Rc<str>,
    node: usize,
}

/// Everything on the screen.
pub struct Interface {
    library: Arc<Library>,
    store: Rc<RefCell<Store>>,
    language: String,
    locale: Arc<Locale>,
    nodes: Nodes,
    placer: TaffyTree<usize>,
    repeats: Vec<Repeat>,
    root: usize,
    /// Where windows are put.
    areas: Vec<usize>,
    /// Heights that the client gave to areas.
    heights: BTreeMap<&'static str, f32>,
    copies: usize,
    view: Size,
    scale: f32,
    restyle: bool,
    /// Something looks different, but everything is in the same place.
    repaint: bool,
    /// There are lines that were not measured yet.
    logs_changed: bool,
    /// Receives what is typed.
    focus: Option<usize>,
    caret: bool,
    reveal: Option<usize>,
    pointer: Pointer,
    hint: Hint,
    /// Whether what is painted now is what the world covers.
    behind: bool,
    /// Elements drawn above all others, such as open lists.
    overlays: Vec<usize>,
    events: Vec<Event>,
    problems: BTreeSet<String>,
    /// Images that could not be read, so they are not tried again every frame.
    missing: BTreeSet<Arc<str>>,
    /// Builds one copy of each list, to check files without data.
    checking: bool,
}

impl Interface {
    pub fn new(library: Arc<Library>, store: Rc<RefCell<Store>>, language: &str) -> Self {
        let mut interface = Self {
            locale: library.locale(language),
            library,
            store,
            language: language.to_owned(),
            nodes: Nodes::default(),
            placer: TaffyTree::new(),
            repeats: Vec::new(),
            root: 0,
            areas: Vec::new(),
            heights: BTreeMap::new(),
            copies: 0,
            view: Size { width: 1280.0, height: 720.0 },
            scale: 1.0,
            restyle: true,
            repaint: false,
            logs_changed: false,
            focus: None,
            caret: true,
            reveal: None,
            pointer: Pointer::default(),
            hint: Hint::default(),
            behind: false,
            overlays: Vec::new(),
            events: Vec::new(),
            problems: BTreeSet::new(),
            missing: BTreeSet::new(),
            checking: false,
        };
        // Rounding is done in screen pixels, which are not the units of the layout when there is a scale.
        interface.placer.disable_rounding();
        interface.build_screen();
        interface
    }

    /// Size of the drawing area in screen pixels, and screen pixels per interface pixel.
    pub fn set_view(&mut self, width: f32, height: f32, scale: f32) {
        let scale = scale.clamp(0.5, 4.0);
        if scale != self.scale {
            self.nodes.texts_mut().for_each(node::TextBox::forget);
            self.nodes.logs_mut().for_each(log::Log::forget);
        }
        self.scale = scale;
        self.view = Size { width: width / scale, height: height / scale };
        self.restyle = true;
    }

    pub fn set_language(&mut self, language: &str) {
        language.clone_into(&mut self.language);
        self.locale = self.library.locale(language);
        self.refresh_all();
    }

    /// Changes every file at once, keeping the windows open, where they were and as far as they were scrolled.
    pub fn reload(&mut self, library: Arc<Library>) -> Result<(), Vec<UiError>> {
        let open: Vec<_> = self.windows().into_iter().map(|(name, node)| (name, self.nodes[node].offset)).collect();
        let scrolls = self.scrolls();
        self.library = library;
        self.locale = self.library.locale(&self.language);
        self.build_screen();
        let mut errors = Vec::new();
        for (name, offset) in open {
            match self.open(&name) {
                Ok(node) => self.nodes[node].offset = offset,
                Err(more) => errors.extend(more),
            }
        }
        self.restore_scrolls(&scrolls);
        self.problems.clear();
        self.missing.clear();
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// A text of the language in use.
    pub fn translate(&self, key: &str, values: &[(&str, Value)]) -> String {
        self.locale.text(key, values)
    }

    /// The color a variable has in the files, such as `--speech-yellow`.
    pub fn color(&self, variable: &str) -> Option<Color> {
        let tokens = read_tokens(&format!("var({variable})"), &self.library.sheet.variables).ok()?;
        match *tokens.as_slice() {
            [Token::Color(color)] => Some(color),
            _ => None,
        }
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    /// The fonts of the screen, and how much it is enlarged, for who paints texts over the map.
    pub fn letters(&self) -> (Arc<[String]>, f32) {
        (self.nodes[self.root].style.text.families.clone(), self.scale)
    }

    pub fn is_open(&self, window: &str) -> bool {
        self.windows().iter().any(|(name, _)| &**name == window)
    }

    pub fn close(&mut self, window: &str) {
        if let Some((_, node)) = self.windows().into_iter().find(|(name, _)| &**name == window) {
            self.remove(node);
            self.restyle = true;
            self.focus_front();
        }
    }

    /// Marks the whole screen, for styles that depend on what the client is doing.
    pub fn mark_screen(&mut self, class: &str, on: bool) {
        let classes = &mut self.nodes[self.root].classes;
        if classes.iter().any(|own| own == class) != on {
            if on {
                classes.push(class.to_owned())
            } else {
                classes.retain(|own| own != class)
            }
            self.restyle = true;
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The nearest element, from the clicked one outwards, that the selector describes.
    pub fn find(&self, event: &Event, selector: &str) -> Result<Option<usize>, String> {
        let selector = Selector::parse(selector)?;
        let found = self.nodes.above(event.node).find(|&node| selector.matches(self.nodes.element(node)));
        Ok(found.filter(|_| self.nodes[event.node].alive))
    }

    /// The item of the list an element belongs to, and the id of the element.
    pub fn details(&self, node: usize) -> (Value, String) {
        let item = self.nodes.above(node).find_map(|node| self.nodes[node].item.clone());
        let value = item.and_then(|path| self.store.borrow().get(&path).cloned()).unwrap_or_default();
        (value, self.nodes[node].id.clone())
    }

    /// Mistakes seen only when running, such as an image that does not exist.
    pub fn problems(&self) -> impl Iterator<Item = &str> {
        self.problems.iter().map(String::as_str)
    }

    pub fn element_count(&self) -> usize {
        self.nodes.alive().count()
    }

    /// Where the first element the selector describes is, in screen pixels, for tests and for driving by script.
    pub fn area(&self, selector: &str) -> Option<Rect> {
        let selector = Selector::parse(selector).ok()?;
        let mut found = self.nodes.alive().filter(|&node| selector.matches(self.nodes.element(node)));
        let shown = found.find(|&node| self.nodes.above(node).all(|node| !self.nodes[node].hidden))?;
        Some(self.nodes[shown].rect.to_pixels(self.scale))
    }

    /// Every text on the screen.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        let shown = |node: &usize| self.nodes.above(*node).all(|node| !self.nodes[node].hidden);
        let shown = self.nodes.alive().filter(move |node| shown(node));
        shown.filter_map(|node| self.nodes[node].text.as_ref()).map(|text| text.text.as_str())
    }

    fn report(&mut self, problem: String) {
        if self.problems.len() < MOST_PROBLEMS {
            self.problems.insert(problem);
        }
    }
}

/// Opens every window with no data, to find what only shows when an element is built.
pub fn check(library: &Arc<Library>, errors: &mut Vec<UiError>) {
    build::check(library, errors);
}
