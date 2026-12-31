// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The marks on the small map: how they are shown, their menu and the window that changes them.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use kinetix_core::Position;
use kinetix_explored::{Explored, ICONS, LONGEST_TEXT, Mark, Marks};
use kinetix_render::Point;
use kinetix_script::entry_of;
use kinetix_ui::Value;

use super::number;
use super::view::View;
use crate::stage::{Asker, Stage};

const WINDOW: &str = "map-mark";
/// Pixels of the picture of a mark, and tiles outside of what is seen where one still can be seen.
const SIZE: i32 = 11;
const AROUND: i32 = 5;
/// More at once would only cover the map.
const MOST_SHOWN: usize = 500;
/// A mark that changed blinks for some time.
const NEW: Duration = Duration::from_secs(15);
const BLINK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Notes {
    /// The tile of the menu or of the window that is open.
    at: Option<Position>,
    new: HashMap<Position, Instant>,
    /// Goes up when a mark changes.
    changes: u32,
    shown: Option<(View, u32, bool)>,
    next: Option<Instant>,
}

/// From the first to the last tile where they are looked for.
fn on<'a>(view: &View, marks: &'a Marks) -> impl Iterator<Item = &'a Mark> + use<'a> {
    let (first, last) = view.corners();
    let near = |(x, y): (u16, u16), by: i32| (i32::from(x) + by, i32::from(y) + by);
    marks.between(near(first, -AROUND), near(last, AROUND), view.floor)
}

/// The first pixel of its picture.
fn corner(view: &View, mark: &Mark) -> (i32, i32) {
    let (x, y) = view.place_of(mark.at);
    (x - SIZE / 2, y - SIZE / 2)
}

impl Notes {
    pub fn close(stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(WINDOW, Value::Nil);
    }

    /// The tile of the mark under a point of the picture.
    pub fn under(at: Point, view: &View, marks: &Marks) -> Option<Position> {
        let covers = |mark: &&Mark| {
            let ((x, y), size) = (corner(view, mark), SIZE as f32);
            let (x, y) = (at.x - x as f32, at.y - y as f32);
            (0.0..size).contains(&x) && (0.0..size).contains(&y)
        };
        on(view, marks).take(MOST_SHOWN).filter(covers).last().map(|mark| mark.at)
    }

    pub fn put(&mut self, at: Position, icon: u8, text: &str, marks: &mut Marks, explored: &Explored, now: Instant) {
        marks.put(Mark { at, icon, text: text.into() }, explored);
        self.new.retain(|_, since| now < *since + NEW);
        self.new.insert(at, now);
        self.changes += 1;
    }

    pub fn show(&mut self, now: Instant, view: &View, marks: &Marks, stage: &mut Stage) {
        self.new.retain(|_, since| now < *since + NEW);
        let first = self.new.values().min().copied();
        // They blink together, from the moment when the first one changed.
        let blinks = first.map_or(0, |first| (now - first).as_millis() / BLINK.as_millis());
        self.next = first.map(|first| first + BLINK * (blinks as u32 + 1));
        let is_lit = first.is_some() && blinks % 2 == 0;
        if self.shown.replace((*view, self.changes, is_lit)) == Some((*view, self.changes, is_lit)) {
            return;
        }
        let described = |mark: &Mark| {
            let (x, y) = corner(view, mark);
            Value::map([
                ("x", number(x)),
                ("y", number(y)),
                ("icon", u32::from(mark.icon).into()),
                ("text", Value::Text(mark.text.clone())),
                ("new", Value::Bool(is_lit && self.new.contains_key(&mark.at))),
            ])
        };
        let shown: Vec<_> = on(view, marks).take(MOST_SHOWN).map(described).collect();
        stage.change("minimap.marks", Value::List(shown));
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.next
    }

    pub fn open_menu(&mut self, at: Position, marks: &Marks, stage: &mut Stage) {
        self.at = Some(at);
        let names = if marks.at(at).is_some() { &["edit-mark", "delete-mark"][..] } else { &["create-mark"] };
        let entry = |(place, name): (usize, &&str)| {
            let text = stage.interface.translate(&format!("context-menu.{name}"), &[]);
            entry_of(&place.to_string(), &text, "", None, false)
        };
        let entries = names.iter().enumerate().map(entry).collect();
        stage.open_things_menu(Asker::Minimap, entries);
    }

    /// What was chosen in the menu: to write the mark, or to take it away.
    pub fn choose(&mut self, chosen: usize, marks: &mut Marks, explored: &Explored, stage: &mut Stage, now: Instant) {
        let Some(at) = self.at else { return };
        if chosen == 0 {
            return self.ask(marks.at(at), stage);
        }
        marks.remove(at, explored);
        self.new.retain(|other, since| *other != at && now < *since + NEW);
        self.changes += 1;
    }

    fn ask(&self, mark: Option<&Mark>, stage: &mut Stage) {
        let given = Value::map([
            ("text", Value::Text(mark.map(|mark| mark.text.clone()).unwrap_or_default())),
            ("icon", mark.map_or(0, |mark| u32::from(mark.icon)).into()),
            ("icons", Value::List((0..u32::from(ICONS)).map(Value::from).collect())),
            ("most", (LONGEST_TEXT as u32).into()),
        ]);
        stage.change(WINDOW, given);
        stage.close(WINDOW);
        stage.open_window(WINDOW);
    }

    /// The window was answered.
    pub fn answer(&mut self, agrees: bool, marks: &mut Marks, explored: &Explored, stage: &mut Stage, now: Instant) {
        if let Some(at) = self.at.take().filter(|_| agrees && stage.interface.is_open(WINDOW)) {
            let icon = stage.number("map-mark.icon").unwrap_or_default() as u8;
            self.put(at, icon, stage.text("map-mark.text").trim(), marks, explored, now);
        }
        Self::close(stage);
    }
}
