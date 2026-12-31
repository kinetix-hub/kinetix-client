// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the height of the game is divided between the map and what is below it.

use std::time::{Duration, Instant};

use kinetix_render::{Rect, Size};
use kinetix_ui::Value;

use crate::layouts::Layouts;
use crate::map;
use crate::stage::Stage;

const WINDOWS: [&str; 2] = ["map-frame", "splitter"];
/// Sizes of the official client, in interface pixels.
const BAR: f32 = 7.0;
const SHORTEST_CHAT: f32 = 90.0;
const TIP_WIDTH: f32 = 60.0;
const DEFAULT_CHAT: f32 = 200.0;
/// The map sticks to a whole size when it is this near, because only then every pixel of it is equal.
const STICKS: f32 = 0.05;
/// The tip waits this long after the pointer leaves.
const TIP_TIME: Duration = Duration::from_millis(500);
/// More than any screen has. What the file says may be anything.
const MOST: f32 = 20_000.0;

/// Who gets the new space when the window grows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grows {
    Map,
    Chat,
    Both,
}

impl Grows {
    fn read(name: &str) -> Self {
        match name {
            "chat" => Self::Chat,
            "both" => Self::Both,
            _ => Self::Map,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::Chat => "chat",
            Self::Both => "both",
        }
    }
}

/// Heights in interface pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heights {
    map: f32,
    chat: f32,
}

pub struct Split {
    /// What the player chose, which a small window may not have room for.
    chosen: Heights,
    seen: Heights,
    grows: Grows,
    /// The heights when the player took hold of the bar.
    held: Option<Heights>,
    tip_shown: bool,
    hide_at: Option<Instant>,
}

impl Default for Split {
    fn default() -> Self {
        // Without a map yet, the chat has its height and the map has the rest.
        let chosen = Heights { map: DEFAULT_CHAT, chat: DEFAULT_CHAT };
        Self { chosen, seen: chosen, grows: Grows::Map, held: None, tip_shown: false, hide_at: None }
    }
}

impl Split {
    /// Shows what was chosen the last time.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let read = layouts.read("layout");
        let number = |name| read.as_ref().and_then(|table| number(table.get(name)?)).unwrap_or(DEFAULT_CHAT);
        let chosen = Heights { map: number("map"), chat: number("chat") };
        let grows = read.as_ref().and_then(|table| table.get("grows")?.as_str()).map_or(Grows::Map, Grows::read);
        *self = Self { chosen, seen: chosen, grows, ..Self::default() };
        stage.change("layout.grows", Value::Text(self.grows.name().into()));
        for window in WINDOWS {
            if !stage.interface.is_open(window) {
                stage.open_window(window);
            }
        }
    }

    pub fn close(stage: &mut Stage) {
        WINDOWS.iter().for_each(|window| stage.close(window));
    }

    /// When the tip has to go away.
    pub fn wake_at(&self) -> Option<Instant> {
        self.hide_at
    }

    /// Follows the player and the size of the window.
    pub fn update(&mut self, now: Instant, stage: &mut Stage, layouts: &Layouts) {
        if !stage.interface.is_open(WINDOWS[1]) {
            return;
        }
        let Some(mut area) = stage.interface.area("#game").filter(|area| !area.is_empty()) else { return };
        // What is over the map has its own height, and is not part of what is divided.
        area.height -= stage.interface.area("#top").map_or(0.0, |top| top.height);
        let scale = stage.interface.letters().1;
        // The bars with actions are between the map and the chat, and at the sides of the map.
        let bar = BAR + stage.taken.below;
        let width = area.width / scale;
        area.width -= (stage.taken.left + stage.taken.right) * scale;
        let grows = Grows::read(&stage.text("layout.grows"));
        if grows != self.grows {
            self.grows = grows;
            self.chosen = self.seen;
            self.keep(layouts);
        }
        if stage.interface.is_pulling() {
            let held = *self.held.get_or_insert(self.seen);
            let read = |name: &str| stage.text(&format!("layout.pull.{name}")).parse::<f32>().unwrap_or_default();
            let (up, x) = (read("up"), read("x"));
            let map = fit((held.map - up) * scale, area, bar, scale) / scale;
            self.chosen = Heights { map, chat: area.height / scale - bar - map };
            let left = (x - TIP_WIDTH / 2.0).min(width - TIP_WIDTH).max(0.0).round();
            stage.change("layout.tip.x", Value::Number(left.into()));
        } else if self.held.take().is_some() {
            self.keep(layouts);
        }
        let map = fit(wanted(self.chosen, self.grows, area.height / scale - bar) * scale, area, bar, scale);
        self.seen = Heights { map: map / scale, chat: (area.height - map) / scale - bar };
        stage.interface.set_area_height("bottom", ((area.height - map) / scale).max(0.0));
        self.show_tip(now, stage);

        let place =
            map::framed(Rect::new(stage.taken.left * scale, 0.0, area.width, map), scale, stage.choices.whole_sizes);
        stage.change("layout.zoom", Value::Number((place.height / map::SEEN.height * 100.0).round().into()));
        let edge = scale.round().max(1.0);
        let style = format!(
            "left: {}px; top: {}px; width: {}px; height: {}px",
            (place.x - edge) / scale,
            (place.y - edge) / scale,
            (place.width + 2.0 * edge) / scale,
            (place.height + 2.0 * edge) / scale
        );
        stage.change("layout.map", Value::Text(style));
    }

    /// It comes when the player takes hold of the bar, and stays while the pointer is on it or on the bar.
    fn show_tip(&mut self, now: Instant, stage: &mut Stage) {
        self.tip_shown |= self.held.is_some();
        if self.held.is_some() || stage.interface.is_over(WINDOWS[1]) {
            self.hide_at = None;
        } else if self.tip_shown && now >= *self.hide_at.get_or_insert(now + TIP_TIME) {
            self.hide_at = None;
            self.tip_shown = false;
        }
        stage.change("layout.tip.shown", Value::Bool(self.tip_shown));
    }

    fn keep(&self, layouts: &Layouts) {
        let mut table = toml::Table::new();
        table.insert("map".into(), f64::from(self.chosen.map.round()).into());
        table.insert("chat".into(), f64::from(self.chosen.chat.round()).into());
        table.insert("grows".into(), self.grows.name().into());
        layouts.keep("layout", Some(table.into()));
    }
}

fn number(value: &toml::Value) -> Option<f32> {
    let number = value.as_float().or_else(|| value.as_integer().map(|number| number as f64))? as f32;
    (0.0..=MOST).contains(&number).then_some(number)
}

/// The height of the map that follows from what was chosen, when it and the chat have this room.
fn wanted(chosen: Heights, grows: Grows, room: f32) -> f32 {
    match grows {
        Grows::Map => room - chosen.chat,
        Grows::Chat => chosen.map,
        Grows::Both => room * chosen.map / (chosen.map + chosen.chat).max(1.0),
    }
}

/// The nearest height the map can have, with its frame, in pixels of the screen. It is never higher than what its width
/// asks for, so that all the rest is of the chat. `bar` is what is between them, in interface pixels.
fn fit(wanted: f32, game: Rect, bar: f32, scale: f32) -> f32 {
    let Size { width, height } = map::SEEN;
    let frame = 2.0 * map::margin(scale);
    let least = (height / 2.0 * scale).round() + frame;
    let by_width = ((game.width - frame) * height / width).floor() + frame;
    let most = by_width.min((game.height - (bar + SHORTEST_CHAT) * scale).floor()).max(least);
    let times = (wanted - frame) / height;
    let whole = times.round() * height + frame;
    if times.round() >= 1.0 && (times - times.round()).abs() <= STICKS && whole <= most {
        whole
    } else {
        wanted.round().clamp(least, most)
    }
}

#[cfg(test)]
mod tests;
