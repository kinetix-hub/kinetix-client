// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where the character talks with NPCs, and trades with one of them. The server opens and closes it.

mod shop;
mod steps;

use kinetix_assets::Appearances;
use kinetix_protocol::{Message, NpcTalk, Order};
use kinetix_render::Point;
use kinetix_script::GameCommand;
use kinetix_state::State;
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use crate::battle::look_of;
use crate::layouts::Layouts;
use crate::stage::Stage;
use shop::{Counter, OPTIONS};

const WINDOW: &str = "npc-dialog";
const WARNING: &str = "trade-warning";
const DATA: &str = "npc";
const INPUT: &str = "npc-input";
const PULL: &str = "npc-size.pull";
const PART: &str = "shop";
/// What is written about it in the file of each character. The place and the size are written by themselves.
const CHOICES: [&str; 5] = ["ignores-capacity", "in-bags", "sells-worn", "searches", "quiet"];
const ORDERS: [&str; 2] = ["buy-order", "sell-order"];
/// Of the chat, from the official `NpcDialog.qml`: as it opens the first time, the least, which is of the whole window there, and the most.
const SIZE: (f32, f32) = (365.0, 350.0);
const LEAST: (f32, f32) = (275.0, 288.0);
const MOST: (f32, f32) = (765.0, 568.0);
/// What is around the chat, with the room that the shop takes when it opens.
const AROUND: (f32, f32) = (235.0, 62.0);
/// Letters of the names of who talks. ASSUMED(15.40): the official client counts pixels.
const MOST_LETTERS: usize = 40;
/// The picture of each word in the file with all of them, by the number that the server gives it.
const PICTURES: [u32; 10] = [1, 2, 3, 0, 5, 6, 4, 7, 8, 9];

#[derive(Debug, Clone, PartialEq)]
struct Given {
    names: Vec<String>,
    look: Value,
    words: Vec<(u8, String)>,
    is_quiet: bool,
    language: String,
}

pub struct Npcs {
    talk: Option<NpcTalk>,
    counter: Counter,
    given: Option<Given>,
    size: (f32, f32),
    /// Before the player pulled its corner.
    held: Option<(f32, f32)>,
    place: Option<(f32, f32)>,
    kept: Option<Kind>,
}

impl Default for Npcs {
    fn default() -> Self {
        Self { talk: None, counter: Counter::default(), given: None, size: SIZE, held: None, place: None, kept: None }
    }
}

impl Npcs {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::NpcTalk(talk) if talk.partners.is_empty() => {
                self.talk = None;
                self.counter.hear(&Message::ShopClosed);
            }
            Message::NpcTalk(talk) => self.talk = Some(talk.clone()),
            message => self.counter.hear(message),
        }
    }

    /// Reads what this character chose.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.kept = layouts.read(PART);
        let kept = self.kept.as_ref().and_then(Kind::as_table);
        let is_on = |name: &str| kept.and_then(|kept| kept.get(name)?.as_bool());
        // ASSUMED(15.40): only the field that searches is there at first.
        let choices = CHOICES.map(|name| (name, is_on(name).unwrap_or(name == "searches").into()));
        let order = |name: &str| kept.and_then(|kept| kept.get(name)?.as_str()).unwrap_or("name").to_owned();
        let orders = ORDERS.map(|name| (name, order(name).into()));
        stage.change(OPTIONS, Value::map(choices.into_iter().chain(orders)));
        let number = |name: &str| kept.and_then(|kept| kept.get(name)?.as_integer()).map(|number| number as f32);
        self.place = number("x").zip(number("y"));
        self.size = fitted(number("width").zip(number("height")).unwrap_or(SIZE));
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.leave(stage, layouts);
        stage.change(DATA, Value::Nil);
        stage.change(OPTIONS, Value::Nil);
        *self = Self::default();
    }

    /// Does what the window asked for. `None` when it is not about this.
    pub fn order_of(&mut self, command: GameCommand) -> Option<Order> {
        Some(match command {
            GameCommand::LeaveNpcs => {
                self.hear(&Message::NpcTalk(NpcTalk::default()));
                Order::LeaveNpcs
            }
            GameCommand::LookInShop(item, fluid) => Order::LookInShop(item, fluid),
            GameCommand::InspectInShop(item, fluid) => Order::LookCloserInShop(item, fluid),
            GameCommand::Buy { ware, amount, ignores_capacity, in_bags } => {
                Order::Buy { ware, amount, ignores_capacity, in_bags }
            }
            GameCommand::Sell { ware, amount, keeps_worn } => Order::Sell { ware, amount, keeps_worn },
            _ => return None,
        })
    }

    /// Whether there is more to show at once.
    pub fn is_waiting(&self) -> bool {
        self.counter.is_waiting()
    }

    pub fn update(&mut self, state: &State, files: &Appearances, stage: &mut Stage, layouts: &Layouts) {
        self.counter.update(state, files, stage);
        self.keep(stage, layouts);
        if self.talk.is_none() && !self.counter.is_open() {
            self.leave(stage, layouts);
            return;
        }
        let given = self.read(state, stage);
        if self.given.as_ref() != Some(&given) {
            show(&given, stage);
            self.given = Some(given);
        }
        if !stage.interface.is_open(WINDOW) {
            stage.change(INPUT, Value::map([("text", "".into())]));
            self.show_size(stage);
            stage.open_window(WINDOW);
            let room = stage.interface.room();
            let (width, height) = (self.size.0 + AROUND.0, self.size.1 + AROUND.1);
            let middle = (((room.width - width) / 2.0).floor(), ((room.height - height) / 2.0).floor());
            let (x, y) = self.place.unwrap_or(middle);
            stage.interface.place_window(WINDOW, Point { x: x.max(0.0), y: y.max(0.0) });
        }
        self.follow_size(stage);
    }

    fn read(&self, state: &State, stage: &Stage) -> Given {
        let talk = self.talk.as_ref();
        let partners = talk.map_or(&[][..], |talk| &talk.partners);
        let known: Vec<_> = partners.iter().filter_map(|id| state.creatures().get(*id)).collect();
        let mut names: Vec<_> = known.iter().map(|who| who.name.clone()).collect();
        if names.is_empty() {
            names.extend(self.counter.name().map(str::to_owned));
        }
        let look = match &known[..] {
            [who] if partners.len() == 1 => look_of(&who.outfit),
            _ => Value::Nil,
        };
        // Who writes in the chat is not talking here.
        let is_quiet = stage.interface.typed_window().is_some_and(|window| window != WINDOW);
        Given {
            names,
            look,
            words: talk.map(|talk| talk.words.clone()).unwrap_or_default(),
            is_quiet,
            language: stage.interface.language().to_owned(),
        }
    }

    fn leave(&mut self, stage: &mut Stage, layouts: &Layouts) {
        if !stage.interface.is_open(WINDOW) {
            return;
        }
        let scale = stage.interface.letters().1;
        if let Some(area) = stage.interface.window_area(WINDOW) {
            self.place = Some(((area.x / scale).round(), (area.y / scale).round()));
        }
        self.held = None;
        self.keep(stage, layouts);
        stage.close(WARNING);
        stage.close(WINDOW);
        stage.change(WARNING, Value::Nil);
        stage.change(INPUT, Value::Nil);
        self.counter.close(stage);
        self.given = None;
    }

    /// Writes what the player chose, when it is something else.
    fn keep(&mut self, stage: &Stage, layouts: &Layouts) {
        if self.held.is_some() || stage.value(OPTIONS) == Value::Nil {
            return;
        }
        let mut kept = Table::new();
        for name in CHOICES {
            kept.insert(name.into(), stage.is_true(&format!("{OPTIONS}.{name}")).into());
        }
        for name in ORDERS {
            kept.insert(name.into(), stage.text(&format!("{OPTIONS}.{name}")).into());
        }
        let mut write = |name: &str, number: f32| drop(kept.insert(name.into(), (number as i64).into()));
        write("width", self.size.0);
        write("height", self.size.1);
        if let Some((x, y)) = self.place {
            write("x", x);
            write("y", y);
        }
        let kept = Some(Kind::Table(kept));
        if kept != self.kept {
            layouts.keep(PART, kept.clone());
            self.kept = kept;
        }
    }

    fn follow_size(&mut self, stage: &mut Stage) {
        let pull = |name: &str| stage.number(&format!("{PULL}.{name}"));
        let Some((right, up)) = pull("right").zip(pull("up")) else {
            self.held = None;
            return;
        };
        let (width, height) = *self.held.get_or_insert(self.size);
        let size = fitted((width + right as f32, height - up as f32));
        if size != self.size {
            self.size = size;
            self.show_size(stage);
        }
    }

    fn show_size(&self, stage: &mut Stage) {
        stage.change("npc.width", Value::Number(self.size.0.into()));
        stage.change("npc.height", Value::Number(self.size.1.into()));
    }
}

fn fitted((width, height): (f32, f32)) -> (f32, f32) {
    (width.clamp(LEAST.0, MOST.0).round(), height.clamp(LEAST.1, MOST.1).round())
}

fn show(given: &Given, stage: &mut Stage) {
    let text = |name: &str| stage.interface.translate(&format!("npc.{name}"), &[]);
    let names = joined(&given.names, &text("and"), &text("others"));
    let names = if names.is_empty() { text("someone") } else { names };
    let words = given.words.iter().map(|(kind, text)| {
        let picture = PICTURES.get(usize::from(*kind)).copied();
        Value::map([("picture", picture.map_or(Value::Nil, Value::from)), ("text", text.as_str().into())])
    });
    let words = (!given.words.is_empty()).then(|| Value::List(words.collect()));
    for (path, value) in [
        ("npc.names", names.into()),
        ("npc.look", given.look.clone()),
        ("npc.words", words.unwrap_or_default()),
        ("npc.quiet", given.is_quiet.into()),
    ] {
        stage.change(path, value);
    }
}

/// `Ana, Bia and Caio`. When there is no room for all of them, the last ones have no name.
fn joined(names: &[String], and: &str, others: &str) -> String {
    let whole = |names: &[&str]| match names {
        [] => String::new(),
        [name] => (*name).to_owned(),
        [first @ .., last] => format!("{} {and} {last}", first.join(", ")),
    };
    let mut shown: Vec<_> = names.iter().map(String::as_str).collect();
    let mut text = whole(&shown);
    while text.chars().count() > MOST_LETTERS && shown.len() > 1 {
        if shown.last() == Some(&others) {
            shown.pop();
        }
        shown.pop();
        shown.push(others);
        text = whole(&shown);
    }
    text
}

#[cfg(test)]
mod tests;
