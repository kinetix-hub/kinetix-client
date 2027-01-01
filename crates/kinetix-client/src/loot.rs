// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Where each kind of loot goes and what is left behind. The server keeps the containers. The list of things is kept
//! here, for each character, and the server is told of it.

use kinetix_assets::{Appearances, Flags};
use kinetix_core::ItemParts;
use kinetix_protocol::{LootPlaces, LootSide, MOST_IN_LOOT_LIST, Order, Spot, Target};
use kinetix_script::LootStep;
use kinetix_state::State;
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use crate::containers::KINDS;
use crate::cyclopedia::items::{LIST_IS_FULL, LISTED};
use crate::hands::Hands;
use crate::layouts::Layouts;
use crate::stage::{Asker, Stage};

pub const WINDOW: &str = "manage-containers";
const NOTICE: &str = "loot-notice";
const DATA: &str = "loot";
const PART: &str = "loot";
/// The two lists: what is left behind, and what is the only thing taken.
const LISTS: [&str; 2] = ["skipped", "accepted"];
/// The kinds that have a container, by number, in the order of the official client.
const ORDER: [u8; 26] = [31, 30, 1, 2, 3, 4, 24, 5, 6, 7, 8, 9, 10, 25, 11, 12, 13, 14, 15, 16, 17, 18, 19, 27, 20, 21];
/// What has no kind, which is the only one without a premium account.
const UNASSIGNED: u8 = 31;
/// Rows that are seen at once. The search finds the others.
const MOST_SHOWN: usize = 200;
const FULL: &str = "The loot list is full. Remove something from it first.";

/// What the player was asked to point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    Container { kind: u8, side: LootSide },
    Thing,
}

/// What decides what is seen in the window.
#[derive(Debug, Clone, PartialEq, Default)]
struct Given {
    search: String,
    language: String,
    has_premium: bool,
    places: LootPlaces,
    accepts: bool,
}

#[derive(Default)]
pub struct Loot {
    is_ready: bool,
    accepts: bool,
    lists: [Vec<u16>; 2],
    /// The server does not say it again when only this changes.
    uses_main: bool,
    told: Option<LootPlaces>,
    wanted: Option<Wanted>,
    given: Option<Given>,
    is_new: bool,
    /// The thing that the Cyclopedia shows, and whether it is in the list.
    looked: Option<(u16, bool)>,
    orders: Vec<Order>,
    /// Why something was not done.
    refusal: Option<&'static str>,
}

fn side(obtains: bool) -> LootSide {
    if obtains { LootSide::Obtain } else { LootSide::Loot }
}

impl Loot {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read(PART);
        let read = |name: &str| kept.as_ref().and_then(|kept| kept.get(name));
        self.accepts = read("accepts").and_then(Kind::as_bool).unwrap_or(false);
        self.lists = LISTS.map(|name| {
            let numbers = read(name).and_then(Kind::as_array).into_iter().flatten().filter_map(Kind::as_integer);
            let mut list: Vec<u16> = Vec::new();
            for id in numbers.filter_map(|id| u16::try_from(id).ok()).take(MOST_IN_LOOT_LIST) {
                if id > 0 && !list.contains(&id) {
                    list.push(id);
                }
            }
            list
        });
        self.is_ready = true;
        self.tell(stage);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        for window in [WINDOW, NOTICE, "clear-loot-list"] {
            stage.close(window);
        }
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    fn list(&self) -> &[u16] {
        let [skipped, accepted] = &self.lists;
        if self.accepts { accepted } else { skipped }
    }

    fn list_mut(&mut self) -> &mut Vec<u16> {
        let [skipped, accepted] = &mut self.lists;
        if self.accepts { accepted } else { skipped }
    }

    /// The server only knows one list, which is the one in use.
    fn tell(&mut self, stage: &mut Stage) {
        self.is_new = true;
        self.orders.retain(|order| !matches!(order, Order::LootList { .. }));
        self.orders.push(Order::LootList { accepts: self.accepts, things: self.list().to_vec() });
        let [skipped, accepted] = LISTS;
        stage.change(&format!("{DATA}.filter"), if self.accepts { accepted } else { skipped }.into());
    }

    fn change_list(&mut self, stage: &mut Stage, layouts: &Layouts, change: impl FnOnce(&mut Vec<u16>)) {
        change(self.list_mut());
        self.keep(layouts);
        self.tell(stage);
    }

    fn keep(&self, layouts: &Layouts) {
        let mut kept = Table::from_iter([("accepts".to_owned(), Kind::Boolean(self.accepts))]);
        for (name, list) in LISTS.into_iter().zip(&self.lists) {
            kept.insert(name.into(), Kind::Array(list.iter().map(|&id| Kind::Integer(id.into())).collect()));
        }
        layouts.keep(PART, Some(kept.into()));
    }

    fn add(&mut self, id: u16, stage: &mut Stage, layouts: &Layouts) {
        if self.list().contains(&id) {
            return;
        }
        if self.list().len() >= MOST_IN_LOOT_LIST {
            self.refusal = Some(FULL);
            return;
        }
        self.change_list(stage, layouts, |list| list.push(id));
    }

    /// The page of a thing in the Cyclopedia also says whether it is in the list, and puts it there.
    fn follow_page(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let [shown, listed] = LISTED;
        let Some(id) = stage.number(shown).map(|id| id as u16) else {
            self.looked = None;
            return;
        };
        let is_listed = self.list().contains(&id);
        if self.looked == Some((id, is_listed)) && stage.is_true(listed) != is_listed {
            if is_listed {
                self.change_list(stage, layouts, |list| list.retain(|&own| own != id));
            } else {
                self.add(id, stage, layouts);
            }
        }
        let is_listed = self.list().contains(&id);
        let is_full = !is_listed && self.list().len() >= MOST_IN_LOOT_LIST;
        for (path, value) in [(listed, is_listed), (LIST_IS_FULL, is_full)] {
            if stage.value(path) != Value::Bool(value) {
                stage.change(path, value.into());
            }
        }
        self.looked = Some((id, is_listed));
    }

    /// What was pressed in the window.
    pub fn obey(&mut self, step: LootStep, hands: &mut Hands, stage: &mut Stage, layouts: &Layouts) {
        if !self.is_ready {
            return;
        }
        let mut wait = |wanted| {
            self.wanted = Some(wanted);
            // The window goes away while the player points at something.
            stage.close(WINDOW);
            hands.choose(Asker::Loot);
        };
        match step {
            LootStep::Choose { kind, obtains } => wait(Wanted::Container { kind, side: side(obtains) }),
            LootStep::Add => wait(Wanted::Thing),
            LootStep::Forget { kind, obtains } => {
                self.orders.push(Order::KeepLootIn { kind, side: side(obtains), container: None });
            }
            LootStep::Open { kind, obtains } => {
                self.orders.push(Order::OpenLootPlace { kind, side: side(obtains) });
            }
            LootStep::Remove(id) => self.change_list(stage, layouts, |list| list.retain(|&own| own != id)),
            LootStep::Clear => self.change_list(stage, layouts, Vec::clear),
        }
    }

    /// Shows what changed. Returns what the server has to be told, and why something was not done.
    pub fn update(
        &mut self,
        state: &State,
        files: &Appearances,
        hands: &mut Hands,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> (Vec<Order>, Option<&'static str>) {
        if !self.is_ready {
            return (Vec::new(), None);
        }
        if self.wanted.is_some() && !hands.is_choosing(Asker::Loot) {
            self.receive(files, hands, stage, layouts);
        }
        if let Some(id) = hands.to_list.take() {
            if self.list().contains(&id) {
                self.change_list(stage, layouts, |list| list.retain(|&own| own != id));
            } else {
                self.add(id, stage, layouts);
            }
        }
        self.follow_page(stage, layouts);
        if self.told.as_ref() != Some(state.loot_places()) {
            self.uses_main = state.loot_places().uses_main;
            self.told = Some(state.loot_places().clone());
            stage.change(&format!("{DATA}.uses-main"), self.uses_main.into());
        }
        self.show(state, files, stage, layouts);
        if std::mem::take(&mut self.is_new) {
            hands.listed = self.list().iter().copied().collect();
        }
        (std::mem::take(&mut self.orders), self.refusal.take())
    }

    /// Uses what the player pointed at, or nothing when they gave up.
    fn receive(&mut self, files: &Appearances, hands: &mut Hands, stage: &mut Stage, layouts: &Layouts) {
        let Some(wanted) = self.wanted.take() else { return };
        stage.open_window(WINDOW);
        let Some(target) = hands.take_picked(Asker::Loot).map(|picked| picked.target) else { return };
        let object = files.object(target.id);
        match wanted {
            Wanted::Container { kind, side } => {
                let is_container = object
                    .is_some_and(|object| object.parts.has(ItemParts::CONTAINER) && !object.flags.has(Flags::CORPSE));
                // Whether a container that is open is carried, only the server knows.
                if is_container && !matches!(target, Target { spot: Spot::Tile { .. }, .. }) {
                    self.orders.push(Order::KeepLootIn { kind, side, container: Some(target) });
                } else {
                    stage.open_window(NOTICE);
                }
            }
            Wanted::Thing => {
                if object.is_some_and(|object| object.flags.has(Flags::TAKEN)) {
                    self.add(target.id, stage, layouts);
                }
            }
        }
    }

    fn show(&mut self, state: &State, files: &Appearances, stage: &mut Stage, layouts: &Layouts) {
        let (main, filter, search) = (format!("{DATA}.uses-main"), format!("{DATA}.filter"), format!("{DATA}.search"));
        if !stage.interface.is_open(WINDOW) {
            // While the player points at something, the window only waits.
            if self.given.take().is_some() && self.wanted.is_none() {
                for name in ["kinds", "things", "search"] {
                    stage.change(&format!("{DATA}.{name}"), Value::Nil);
                }
            }
            return;
        }
        if stage.is_true(&main) != self.uses_main {
            self.uses_main = !self.uses_main;
            self.orders.push(Order::KeepLootInMain(self.uses_main));
        }
        let accepts = stage.text(&filter) == LISTS[1];
        if accepts != self.accepts {
            self.accepts = accepts;
            self.keep(layouts);
            self.tell(stage);
            stage.change(&search, Value::Nil);
        }
        let given = Given {
            search: stage.text(&search).trim().to_lowercase(),
            language: stage.interface.language().to_owned(),
            has_premium: state.standing().has_premium,
            places: state.loot_places().clone(),
            accepts,
        };
        if !self.is_new && self.given.as_ref() == Some(&given) {
            return;
        }
        let kinds = ORDER.map(|kind| row(kind, &given, stage));
        let mut things: Vec<_> = self.list().iter().map(|&id| (files.name(id), id)).collect();
        // ASSUMED(15.40): by name.
        things.sort_unstable();
        things.retain(|(name, _)| name.to_lowercase().contains(&given.search));
        let hidden = things.len().saturating_sub(MOST_SHOWN);
        let nameless = stage.interface.translate("container.kinds.unknown", &[]);
        let things = things.into_iter().take(MOST_SHOWN).map(|(name, id)| {
            let name = if name.is_empty() { &nameless } else { name };
            Value::map([("number", u32::from(id).into()), ("name", name.into()), ("thing", thing(id))])
        });
        let things = Value::List(things.collect());
        stage.change(&format!("{DATA}.things"), things);
        stage.change(&format!("{DATA}.hidden"), if hidden > 0 { (hidden as u32).into() } else { Value::Nil });
        stage.change(&format!("{DATA}.kinds"), Value::List(kinds.into()));
        stage.change(&format!("{DATA}.premium"), given.has_premium.into());
        self.given = Some(given);
    }
}

/// One of what has this number, or nothing for zero.
fn thing(id: u16) -> Value {
    if id == 0 { Value::Nil } else { Value::map([("id", u32::from(id).into()), ("amount", 1.into())]) }
}

fn row(kind: u8, given: &Given, stage: &Stage) -> Value {
    let name = KINDS.get(usize::from(kind)).copied().unwrap_or("unknown");
    let name = stage.interface.translate(&format!("container.kinds.{name}"), &[]);
    let place = given.places.places.iter().find(|place| place.kind == kind).copied().unwrap_or_default();
    Value::map([
        ("number", u32::from(kind).into()),
        ("name", name.into()),
        ("locked", (kind != UNASSIGNED && !given.has_premium).into()),
        ("loot", thing(place.loot)),
        ("obtain", thing(place.obtain)),
    ])
}

#[cfg(test)]
mod tests;
