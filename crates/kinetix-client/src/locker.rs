// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The search in the locker: which things are in the depot, in the stash and in the inbox, and where.

use std::collections::BTreeMap;

use kinetix_assets::{Appearance, Appearances};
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
use crate::wares::{self, Filter};

const WINDOW: &str = "depot-search";
const DATA: &str = "locker";
/// What the player does in the window.
const CHOICE: &str = "locker-choice";
const PLACES: [&str; 3] = ["depot", "stash", "inbox"];
/// Things that are seen at once. The search finds the others.
const MOST_SHOWN: usize = 1_000;
const MOST_CLASS: u8 = 4;
const MOST_TIER: u8 = 10;

/// The place of something that was found, by what the window says under the pointer.
pub fn place_of(path: &str, stage: &Stage) -> Option<(bool, u8)> {
    let place = path.strip_prefix(DATA)?.strip_prefix(".items.")?.parse().ok()?;
    Some((stage.text("locker-choice.place") == "inbox", place))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    filter: Filter,
    tier: Option<u8>,
    only_stored: bool,
    language: String,
}

#[derive(Default)]
pub struct Locker {
    /// How many of each type and tier, after the server said it.
    stored: Option<BTreeMap<(u16, u8), u16>>,
    found: Option<Box<Found>>,
    stash: Stash,
    is_new: bool,
    is_open: bool,
    given: Option<Given>,
    place: String,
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
        let tier_of = |id: u16, tier: u8| files.object(id).filter(has_tier).map(|_| tier);
        Some(match command {
            GameCommand::OpenSearch => Order::OpenSearch,
            GameCommand::Search if self.is_open => {
                let chosen = stage.text("locker-choice.chosen");
                let (id, tier) = chosen.split_once(':')?;
                let (id, tier) = (id.parse().ok()?, tier.parse().ok()?);
                Order::Search { id, tier: tier_of(id, tier) }
            }
            GameCommand::TakeFound => {
                let found = self.found.as_ref()?;
                let in_inbox = stage.text("locker-choice.place") == "inbox";
                Order::TakeFound { id: found.id, tier: tier_of(found.id, found.tier), in_inbox }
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
            let choice = [("search", ""), ("buyer", ""), ("class", "all"), ("tier", "all"), ("kind", "")];
            stage.change(CHOICE, Value::map(choice.map(|(name, value)| (name, value.into()))));
            stage.open_window(WINDOW);
            self.is_open = true;
        }
        let is_new = std::mem::take(&mut self.is_new);
        match self.found.take() {
            Some(found) => {
                self.show_found(&found, is_new, files, stage);
                self.found = Some(found);
            }
            None => self.show_list(is_new, state, files, stage),
        }
        None
    }

    fn show_list(&mut self, is_new: bool, state: &State, files: &Appearances, stage: &mut Stage) {
        let text = |name: &str| stage.text(&format!("{CHOICE}.{name}"));
        let is_on = |name: &str| stage.is_true(&format!("{CHOICE}.{name}"));
        let search = text("search").trim().to_lowercase();
        let kind = text("kind");
        let filter = Filter {
            // ASSUMED(15.40): what is written is looked for in every kind.
            kind: if search.is_empty() { kind.clone() } else { wares::ALL.into() },
            buyer: text("buyer"),
            level: is_on("level").then(|| state.player().level),
            vocation: is_on("vocation").then(|| wares::vocation(state.standing().vocation)),
            one_handed: is_on("one-handed"),
            two_handed: is_on("two-handed"),
            class: text("class").parse().ok(),
            search,
        };
        let given = Given {
            filter,
            tier: text("tier").parse().ok(),
            only_stored: is_on("only-stored"),
            language: stage.interface.language().to_owned(),
        };
        if self.given.as_ref().is_none_or(|before| before.language != given.language) {
            let numbers = |most: u8| ["all".to_owned()].into_iter().chain((0..=most).map(|number| number.to_string()));
            stage.change("locker.kinds", wares::listed(wares::kinds(stage)));
            stage.change("locker.buyers", wares::buyers(files));
            stage.change("locker.classes", wares::listed(numbers(MOST_CLASS)));
            stage.change("locker.tiers", wares::listed(numbers(MOST_TIER)));
        }
        // What is written takes the kind away, and the other way around.
        let was_searching = self.given.as_ref().is_some_and(|before| !before.filter.search.is_empty());
        if !given.filter.search.is_empty() && !kind.is_empty() {
            let (path, value) = if was_searching { ("search", "") } else { ("kind", "") };
            stage.change(&format!("{CHOICE}.{path}"), value.into());
            if was_searching {
                return self.show_list(true, state, files, stage);
            }
        }
        if !is_new && self.given.as_ref() == Some(&given) {
            return;
        }
        let has_arms = given.filter.has_arms();
        stage.change("locker.has-arms", has_arms.into());
        if !has_arms && (given.filter.one_handed || given.filter.two_handed) {
            stage.change(&format!("{CHOICE}.one-handed"), false.into());
            stage.change(&format!("{CHOICE}.two-handed"), false.into());
            return self.show_list(is_new, state, files, stage);
        }
        let rows = self.rows(&given, files);
        let hidden = rows.len().saturating_sub(MOST_SHOWN);
        let rows = rows.into_iter().take(MOST_SHOWN).map(|(id, tier, amount)| {
            Value::map([
                ("key", format!("{id}:{tier}").into()),
                ("number", u32::from(id).into()),
                ("name", files.name(id).into()),
                ("tier", u32::from(tier).into()),
                ("units", u32::from(amount).into()),
                ("is-empty", (amount == 0).into()),
                ("thing", thing(id, tier, amount.into())),
            ])
        });
        stage.change("locker.things", Value::List(rows.collect()));
        stage.change("locker.hidden", if hidden > 0 { (hidden as u32).into() } else { Value::Nil });
        stage.change("locker.found", Value::Nil);
        stage.change("locker.items", Value::Nil);
        self.given = Some(given);
    }

    fn rows(&self, given: &Given, files: &Appearances) -> Vec<(u16, u8, u16)> {
        let Some(stored) = &self.stored else { return Vec::new() };
        let mut all = stored.clone();
        if !given.only_stored {
            for (id, _) in files.marketed() {
                let tier = given.tier.filter(|_| files.object(id).is_some_and(|object| has_tier(&object)));
                all.entry((id, tier.unwrap_or_default())).or_default();
            }
        }
        let is_seen =
            |&(id, tier): &(u16, u8)| given.tier.is_none_or(|wanted| wanted == tier) && given.filter.allows(id, files);
        let mut rows: Vec<_> = all.into_iter().filter(|(one, _)| is_seen(one)).collect();
        rows.sort_by_cached_key(|((id, tier), _)| (files.name(*id).to_lowercase(), *id, *tier));
        rows.into_iter().map(|((id, tier), amount)| (id, tier, amount)).collect()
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

fn has_tier(object: &&Appearance) -> bool {
    object.parts.has(ItemParts::TIER)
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
