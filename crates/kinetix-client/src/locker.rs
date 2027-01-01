// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The search in the locker: which things are in the depot, in the stash and in the inbox, and where.

use kinetix_assets::Appearances;
use kinetix_core::ItemParts;
use kinetix_protocol::{Found, Item, Message, Order};
use kinetix_script::GameCommand;
use kinetix_state::State;
use kinetix_ui::Value;

use crate::analysers::Prices;
use crate::game::Game;
use crate::layouts::Layouts;
use crate::stage::Stage;
use crate::stash::{Stash, thing};
use crate::wares::{Catalogue, Stock, has_tier};

const WINDOW: &str = "depot-search";
const DATA: &str = "locker";
/// What the player does in the window.
const CHOICE: &str = "locker-choice";
const PLACES: [&str; 3] = ["depot", "stash", "inbox"];

/// The place of something that was found, by what the window says under the pointer.
pub fn place_of(path: &str, stage: &Stage) -> Option<(bool, u8)> {
    let place = path.strip_prefix(DATA)?.strip_prefix(".items.")?.parse().ok()?;
    Some((stage.text("locker-choice.place") == "inbox", place))
}

pub struct Locker {
    /// How many of each type and tier, after the server said it.
    stored: Option<Stock>,
    found: Option<Box<Found>>,
    stash: Stash,
    is_new: bool,
    is_open: bool,
    catalogue: Catalogue,
    place: String,
}

impl Default for Locker {
    fn default() -> Self {
        Self {
            stored: None,
            found: None,
            stash: Stash::default(),
            is_new: false,
            is_open: false,
            catalogue: Catalogue::new(DATA, CHOICE),
            place: String::new(),
        }
    }
}

impl Locker {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Stash(things) => self.stash.hear(things),
            Message::Stored(stored) => {
                self.stored = Some(stored.iter().map(|one| ((one.id, one.tier), one.amount)).collect());
                (self.found, self.is_new) = (None, true);
            }
            Message::Found(found) => (self.found, self.is_new) = (Some(found.clone()), true),
            Message::SearchClosed => (self.stored, self.found, self.is_new) = (None, None, true),
            _ => {}
        }
    }

    /// Reads what this character chose.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.stash.open(stage, layouts);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        self.leave(stage);
        self.stash.close(stage);
    }

    /// Ends the search.
    fn leave(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(DATA, Value::Nil);
        stage.change(CHOICE, Value::Nil);
        *self = Self { stash: std::mem::take(&mut self.stash), ..Self::default() };
    }

    /// Does what the windows asked for. `None` when it is not about this.
    pub fn order_of(&self, command: GameCommand, files: &Appearances, stage: &Stage) -> Option<Order> {
        Some(match command {
            GameCommand::OpenSearch => Order::OpenSearch,
            GameCommand::Search if self.is_open => {
                let (id, tier) = self.catalogue.chosen(files, stage)?;
                Order::Search { id, tier }
            }
            GameCommand::TakeFound => {
                let found = self.found.as_ref()?;
                let in_inbox = stage.text("locker-choice.place") == "inbox";
                let tier = has_tier(found.id, files).then_some(found.tier);
                Order::TakeFound { id: found.id, tier, in_inbox }
            }
            _ => return None,
        })
    }

    /// How many of it are in the stash, as its window or the search said.
    pub fn in_stash(&self, id: u16) -> u32 {
        let found = self.found.as_ref().filter(|found| found.id == id).map_or(0, |found| found.stash);
        found.max(self.stash.amount(id))
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, prices: &Prices, stage: &mut Stage, layouts: &Layouts) -> Option<Order> {
        self.stash.update(&game.appearances, prices, stage, layouts);
        self.update_search(&game.state, &game.appearances, stage)
    }

    fn update_search(&mut self, state: &State, files: &Appearances, stage: &mut Stage) -> Option<Order> {
        // The player closed it.
        if self.is_open && !self.is_new && !stage.interface.is_open(WINDOW) {
            self.leave(stage);
            return Some(Order::CloseSearch);
        }
        if self.stored.is_none() {
            if self.is_open {
                self.leave(stage);
            }
            self.is_new = false;
            return None;
        }
        if !self.is_open {
            self.catalogue.begin(stage);
            stage.open_window(WINDOW);
            self.is_open = true;
        }
        let is_new = std::mem::take(&mut self.is_new);
        match self.found.take() {
            Some(found) => {
                self.show_found(&found, is_new, files, stage);
                self.found = Some(found);
            }
            None => {
                let none = Stock::new();
                self.catalogue.show(is_new, self.stored.as_ref().unwrap_or(&none), state, files, stage);
                if is_new {
                    stage.change("locker.found", Value::Nil);
                    stage.change("locker.items", Value::Nil);
                }
            }
        }
        None
    }

    fn show_found(&mut self, found: &Found, is_new: bool, files: &Appearances, stage: &mut Stage) {
        let counts = [found.depot.0, found.stash, found.inbox.0];
        let choice = format!("{CHOICE}.place");
        if is_new {
            // The first place that has it, unless the one that is seen still does.
            let has = |name: &str| PLACES.iter().zip(counts).any(|(own, count)| *own == name && count > 0);
            if !has(&stage.text(&choice)) || stage.value("locker.found") == Value::Nil {
                let first = PLACES.into_iter().find(|name| has(name)).unwrap_or("depot");
                stage.change(&choice, first.into());
            }
        }
        let place = stage.text(&choice);
        if !is_new && self.place == place {
            return;
        }
        let object = files.object(found.id);
        let items = match place.as_str() {
            "depot" => found.depot.1.as_slice(),
            "inbox" => &found.inbox.1,
            _ => &[],
        };
        let is_container = object.is_some_and(|object| object.parts.has(ItemParts::CONTAINER));
        let places = PLACES.into_iter().zip(counts).map(|(name, count)| {
            let picture = if count == 1 { "one" } else { "many" };
            Value::map([
                ("name", name.into()),
                ("units", count.into()),
                ("is-empty", (count == 0).into()),
                ("words", picture.into()),
            ])
        });
        let value = Value::map([
            ("number", u32::from(found.id).into()),
            ("name", files.name(found.id).into()),
            ("tier", if found.tier > 0 { u32::from(found.tier).into() } else { Value::Nil }),
            ("places", Value::List(places.collect())),
            ("stash", if found.stash > 0 { thing(found.id, 0, found.stash) } else { Value::Nil }),
            ("is-container", is_container.into()),
            ("can-take", (!is_container && !items.is_empty()).into()),
        ]);
        stage.change("locker.found", value);
        stage.change("locker.items", Value::List(items.iter().map(shown).collect()));
        self.place = place;
    }
}

fn shown(item: &Item) -> Value {
    Value::map([
        ("id", u32::from(item.id).into()),
        ("amount", u32::from(item.amount).into()),
        ("count", if item.amount > 1 { u32::from(item.amount).into() } else { Value::Nil }),
        ("tier", if item.tier > 0 { u32::from(item.tier).into() } else { Value::Nil }),
    ])
}

#[cfg(test)]
mod tests;
