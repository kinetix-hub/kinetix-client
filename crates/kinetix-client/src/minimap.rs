// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The small map: what was seen of the world, the marks on it, and the way to where the player clicks.

mod journey;
mod marks;
mod seen;
mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use kinetix_assets::Appearances;
use kinetix_core::{GROUND_FLOOR, Position};
use kinetix_explored::{BLOCKED, Explored, Marks};
use kinetix_protocol::{Message, Order};
use kinetix_render::Point;
use kinetix_script::GameCommand;
use kinetix_state::State;
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use crate::atlas::home::{self, Home};
use crate::atlas::{self, Around, Atlas};
use crate::game::Game;
use crate::hands::Button;
use crate::layouts::Layouts;
use crate::stage::{Asker, Stage};
pub use journey::Journey;
use marks::Notes;
use view::{HEIGHT, View, WIDTH};

const WINDOW: &str = "minimap";
const DATA: &str = "minimap";
/// The name of what is drawn, for the windows.
const PICTURE: &str = "minimap";
/// How far the pointer goes with the button down before the map goes with it, in interface pixels.
const DRAGGED: f32 = 10.0;
/// Tiles to each side of the character that a way can go through.
const REACH: u16 = 110;
/// Wide as the image of the day, which has the night in its middle, and the edge of the compass.
const DAY: f64 = 124.0;
const EDGE: f64 = 6.0;
const MINUTES: f64 = 24.0 * 60.0;

/// Calls the window from another thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

struct Press {
    from: Point,
    last: Point,
    button: Button,
    is_drag: bool,
}

/// What was seen, while someone plays.
struct Seen {
    explored: Explored,
    marks: Marks,
}

pub struct Minimap {
    /// Where the files are. Nowhere in proofs, which only remember.
    folder: Option<PathBuf>,
    wake: Wake,
    seen: Option<Seen>,
    view: View,
    own: Option<Position>,
    journey: Journey,
    notes: Notes,
    press: Option<Press>,
    /// The map of the whole world, with the same marks.
    atlas: Atlas,
    /// A house on the map of the world.
    home: Home,
    /// What the picture was made of.
    drawn: Option<(View, u64)>,
    crosshair: Option<(i32, i32, bool)>,
    time: Option<(u8, u8)>,
}

impl Minimap {
    pub fn new(folder: Option<PathBuf>, wake: Wake) -> Self {
        Self {
            folder,
            wake,
            seen: None,
            view: View::default(),
            own: None,
            journey: Journey::default(),
            notes: Notes::default(),
            press: None,
            atlas: Atlas::default(),
            home: Home::default(),
            drawn: None,
            crosshair: None,
            time: None,
        }
    }

    pub fn open(&mut self, stage: &mut Stage) {
        if self.seen.is_none() {
            let wake = self.wake.clone();
            let explored = Explored::open(self.folder.clone(), move || wake());
            self.seen = Some(Seen { explored, marks: Marks::open(self.folder.clone()) });
            stage.change(DATA, Value::map([("floor", u32::from(GROUND_FLOOR).into())]));
        }
        stage.open_window(WINDOW);
    }

    /// Writes what is still to be written, and forgets it.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        Notes::close(stage);
        self.atlas.close(stage);
        stage.change(DATA, Value::Nil);
        *self = Self::new(self.folder.clone(), self.wake.clone());
    }

    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::MapMark { at, icon, text } => {
                if let Some(Seen { explored, marks }) = &mut self.seen {
                    self.notes.put(*at, *icon, text, marks, explored, now);
                }
            }
            Message::Atlas(news) => self.atlas.hear(news),
            Message::Houses(news) => self.atlas.hear_houses(news),
            // ASSUMED(15.40): who finds someone in the way stops, and does not look for another way.
            Message::StepRefused(_) => self.journey.give_up(),
            _ => {}
        }
    }

    /// Something changed around the character.
    pub fn look(&mut self, state: &State, files: &Appearances) {
        if let Some(seen) = &mut self.seen {
            seen::record(state, files, &mut seen.explored);
        }
    }

    /// Returns whether there is something new to draw.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage, layouts: &Layouts) -> bool {
        let Some(Seen { explored, marks }) = &mut self.seen else { return false };
        let Some(own) = game.state.map().center() else { return false };
        if self.own.replace(own) != Some(own) {
            self.view.center_on(own);
        }
        if let Some(chosen) = stage.take_choice(Asker::Minimap) {
            self.notes.choose(chosen, marks, explored, stage, now);
        }
        explored.update(now);
        let around = |at: u16| (at.saturating_sub(REACH), at.saturating_add(REACH));
        let ((left, right), (top, bottom)) = (around(own.x), around(own.y));
        explored.want((left, top), (right, bottom), own.z);
        let (first, last) = self.view.corners();
        explored.want(first, last, self.view.floor);
        let made_of = (self.view, explored.revision());
        let is_new = self.drawn != Some(made_of);
        if is_new {
            if self.drawn.is_none_or(|(view, _)| view.floor != self.view.floor) {
                stage.change("minimap.floor", u32::from(self.view.floor).into());
            }
            stage.images.draw(PICTURE, WIDTH, HEIGHT, self.view.picture(explored));
            self.drawn = Some(made_of);
        }
        self.notes.show(now, &self.view, marks, stage);
        let crosshair = (own.z == self.view.floor).then(|| {
            let (x, y) = self.view.place_of(own);
            let [.., blue] = kinetix_core::light_color(explored.color(own));
            (x - 3, y - 3, blue == u8::MAX)
        });
        if self.crosshair != crosshair || is_new {
            self.crosshair = crosshair;
            let shown = crosshair.map_or(Value::Nil, |(x, y, is_dark)| {
                Value::map([("x", number(x)), ("y", number(y)), ("dark", Value::Bool(is_dark))])
            });
            stage.change("minimap.crosshair", shown);
        }
        let time = game.state.world_time();
        if self.time.replace(time) != Some(time) {
            stage.change("minimap.time", Value::Number(-day_offset(time)));
        }
        let has_house = self.home.update(now, game, explored, &self.wake, stage);
        let around = Around { game, explored, marks, own: Some(own), layouts };
        self.atlas.update(now, around, &self.wake, stage) || is_new || has_house
    }

    /// What to ask the server for.
    pub fn take_orders(&mut self) -> Vec<Order> {
        self.atlas.take_orders()
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let explored = self.seen.as_ref().and_then(|seen| seen.explored.wake_at());
        explored.into_iter().chain(self.notes.wake_at()).chain(self.atlas.wake_at()).chain(self.home.wake_at()).min()
    }

    /// Goes to this tile, one part of the way after the other.
    pub fn go(&mut self, to: Position) {
        self.journey.go(to);
    }

    /// The player does something else.
    pub fn give_up(&mut self) {
        self.journey.give_up();
    }

    /// How slow a tile is for who walks by itself. With `crosses`, also through what is avoided.
    pub fn cost(&self, state: &State, files: &Appearances, at: Position, crosses: bool) -> u8 {
        self.seen.as_ref().map_or(BLOCKED, |seen| seen::cost(state, files, &seen.explored, at, crosses))
    }

    /// The next part of the way, or why there is none.
    pub fn travel(&mut self, state: &State, files: &Appearances) -> (Option<Order>, Option<&'static str>) {
        let (Some(own), Some(seen)) = (state.map().center(), &self.seen) else { return (None, None) };
        self.journey.next(own, |at| seen::cost(state, files, &seen.explored, at, false))
    }

    /// Before the interface knows of it, so that a press that closes a menu does nothing else.
    pub fn press(&mut self, button: Button, at: Point, stage: &Stage) {
        let pointed = stage.interface.picture_under().filter(|_| !stage.interface.has_popup());
        let is_free = pointed.is_some();
        let pointed = pointed.map(|pointed| pointed.name).unwrap_or_default();
        if pointed == atlas::PICTURE && button == Button::Left {
            self.atlas.press(at);
        }
        if home::is_it(&pointed) && button == Button::Left {
            self.home.press(at);
        }
        let is_over = pointed == PICTURE;
        self.press = (is_over && is_free).then_some(Press { from: at, last: at, button, is_drag: false });
    }

    pub fn moved(&mut self, at: Point, stage: &Stage) {
        let under = stage.interface.picture_under();
        let inside =
            |is_it: &dyn Fn(&str) -> bool| under.as_ref().filter(|under| is_it(&under.name)).map(|under| under.at);
        let scale = stage.interface.letters().1.max(f32::EPSILON);
        self.atlas.moved(at, scale, inside(&|name| name == atlas::PICTURE));
        self.home.moved(at, scale, inside(&home::is_it));
        let Some(press) = self.press.as_mut().filter(|press| press.button == Button::Left) else { return };
        let scale = stage.interface.letters().1.max(f32::EPSILON);
        press.is_drag |= (at.x - press.from.x).hypot(at.y - press.from.y) >= DRAGGED * scale;
        if press.is_drag {
            let moved = |last: f32, at: f32| f64::from((last - at) / scale);
            self.view.drag(moved(press.last.x, at.x), moved(press.last.y, at.y));
            press.last = at;
        }
    }

    pub fn release(&mut self, button: Button, stage: &mut Stage) {
        let inside = stage.interface.picture_under().filter(|pointed| pointed.name == atlas::PICTURE);
        let inside = inside.map(|pointed| pointed.at);
        if button == Button::Left {
            self.home.release();
            if let Some(to) = self.atlas.release(inside, stage) {
                self.go(to);
            }
        } else if let (Some(at), Some(Seen { marks, .. })) = (inside.and_then(|at| self.atlas.tile_at(at)), &self.seen)
        {
            self.notes.open_menu(at, marks, stage);
        }
        let Some(press) = self.press.take_if(|press| press.button == button) else { return };
        let pointed = stage.interface.picture_under().filter(|pointed| pointed.name == PICTURE);
        let (Some(pointed), Some(Seen { marks, .. })) = (pointed.filter(|_| !press.is_drag), &self.seen) else {
            return;
        };
        let at = Notes::under(pointed.at, &self.view, marks).or_else(|| self.view.tile_at(pointed.at));
        match (button, at) {
            (Button::Left, Some(at)) => self.go(at),
            (Button::Right, Some(at)) => self.notes.open_menu(at, marks, stage),
            (_, None) => {}
        }
    }

    /// Whether it was for this map.
    pub fn obey(&mut self, command: GameCommand, now: Instant, stage: &mut Stage) -> bool {
        match command {
            GameCommand::ScrollMap(0, 0) => self.view.center_on(self.own.unwrap_or_default()),
            GameCommand::ScrollMap(x, y) => self.view.scroll(x, y),
            GameCommand::ZoomMap(steps) => self.view.zoom(steps),
            GameCommand::ShowFloor(floor) => self.view.show(floor),
            GameCommand::KeepMark(is_agreed) => {
                if let Some(Seen { explored, marks }) = &mut self.seen {
                    self.notes.answer(is_agreed, marks, explored, stage, now);
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether the map of the world is under the pointer and took the key.
    pub fn key(&mut self, code: KeyCode, has_ctrl: bool, stage: &mut Stage) -> bool {
        let way = |x: i32, y: i32| ("way", Value::map([("x", number(x)), ("y", number(y))]));
        let (name, value) = match code {
            _ if !self.atlas.is_pointed() => return false,
            KeyCode::ArrowUp => way(0, -1),
            KeyCode::ArrowDown => way(0, 1),
            KeyCode::ArrowLeft => way(-1, 0),
            KeyCode::ArrowRight => way(1, 0),
            KeyCode::PageUp => ("floors", number(-1)),
            KeyCode::PageDown => ("floors", number(1)),
            KeyCode::End => ("zoom", number(1)),
            KeyCode::KeyE if has_ctrl => ("zoom", number(1)),
            KeyCode::Home => ("zoom", number(-1)),
            _ => return false,
        };
        stage.change(&format!("{}.{name}", atlas::CHOICE), value);
        true
    }

    pub fn move_floor(&mut self, floors: i8) {
        self.view.show(self.view.floor.saturating_add_signed(floors));
    }
}

fn number(number: i32) -> Value {
    Value::Number(number.into())
}

/// How far the image of the day goes to the left. It begins at noon.
fn day_offset((hour, minute): (u8, u8)) -> f64 {
    let passed = (f64::from(hour) * 60.0 + f64::from(minute)) / MINUTES;
    (DAY * (passed + 0.5) % DAY + EDGE).round()
}

#[cfg(test)]
mod tests;
