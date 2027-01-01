// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows of the containers that are open. The server says which are, and each one has its own window.

use std::collections::BTreeMap;
use std::time::Instant;

use kinetix_assets::Appearances;
use kinetix_protocol::{Container, Item, Order};
use kinetix_script::GameCommand;
use kinetix_state::{State, UNCOUNTED};
use kinetix_ui::{Value, copy_of};
use toml::{Table, Value as Kind};

use crate::inventory::{Left, described};
use crate::layouts::Layouts;
use crate::stage::Stage;

const WINDOW: &str = "container";
const PART: &str = "containers";
const DATA: &str = "containers";
/// What the player chose about the order of what is inside, for all of them.
const CHOICES: [&str; 3] = ["containers-first", "nested", "move-nested"];
/// Things stay where the player leaves them.
// ASSUMED(15.40): it is off in each session, as the files that the official client keeps do not have it.
const MANUAL: &str = "manual";
/// Questions that the player does not want to be asked again.
const SILENT: [&str; 3] = ["sort-silent", "move-silent", "stow-silent"];
/// How the slots are placed, from the official `container.qml`.
const SLOTS_IN_ROW: usize = 4;
const SLOT: usize = 37;
const TOP: usize = 4;
const BOTTOM: usize = 6;
const LEFT: usize = 7;
const FOOTER: usize = 24;
/// Title and lower border of the panel.
const FRAME: usize = 19;
/// Kinds of loot, by the number of their bits. The languages have a text for each.
pub const KINDS: [&str; 32] = [
    "unknown",
    "armors",
    "amulets",
    "boots",
    "containers",
    "decoration",
    "food",
    "helmets",
    "legs",
    "others",
    "potions",
    "rings",
    "runes",
    "shields",
    "tools",
    "valuables",
    "ammunition",
    "axes",
    "clubs",
    "distance",
    "swords",
    "wands",
    "premium-scrolls",
    "tibia-coins",
    "creature-products",
    "quivers",
    "soul-cores",
    "fists",
    "unknown",
    "unknown",
    "gold",
    "unassigned",
];

struct Shown {
    told: Container,
    /// As high as the first time, whatever comes into it later.
    first_height: usize,
    /// The player closed it, and the server does not know yet.
    is_closing: bool,
}

#[derive(Default)]
pub struct Containers {
    /// Nothing is shown before the bars are in their places.
    is_ready: bool,
    shown: BTreeMap<u8, Shown>,
    choices: Table,
    is_manual: bool,
    language: String,
    left: Left,
}

/// Which place of which container is at this part of the data. Without a place, it is the container as a whole.
pub fn place_of(path: &str) -> Option<(u8, Option<u8>)> {
    let (window, inside) = path.strip_prefix(DATA)?.strip_prefix('.')?.split_once('.')?;
    let slot = match inside.split_once('.') {
        None if inside == "any" => None,
        Some(("items", slot)) => Some(slot.parse().ok()?),
        _ => return None,
    };
    Some((window.parse().ok()?, slot))
}

impl Containers {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read(PART);
        for name in CHOICES.into_iter().chain(SILENT) {
            let is_on = kept.as_ref().and_then(|kept| kept.get(name)?.as_bool()).unwrap_or(false);
            stage.change(&choice(name), Value::Bool(is_on));
        }
        stage.change(&choice(MANUAL), Value::Bool(false));
        self.choices = choices(stage);
        // Their panels were closed with the others.
        self.shown.clear();
        self.is_ready = true;
    }

    pub fn close(&mut self, stage: &mut Stage) {
        for window in self.shown.keys() {
            stage.close(&copy_of(WINDOW, window));
        }
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    /// Whether the things stay where the player puts them, or in the order that was chosen.
    pub fn toggle_manual(&self, stage: &mut Stage) {
        let path = choice(MANUAL);
        stage.change(&path, Value::Bool(!stage.is_true(&path)));
    }

    /// Shows what the server says and returns what it has to be told.
    pub fn update(&mut self, state: &State, files: &Appearances, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        if !self.is_ready {
            return Vec::new();
        }
        let given = choices(stage);
        let is_manual = stage.is_true(&choice(MANUAL));
        let expiry = stage.choices.expiry;
        let left = Left::new(expiry.containers, expiry.unused);
        let is_new = given != self.choices
            || is_manual != self.is_manual
            || self.language != stage.interface.language()
            || left != self.left;
        self.left = left;
        if given != self.choices {
            layouts.keep(PART, Some(given.clone().into()));
            self.choices = given;
        }
        stage.interface.language().clone_into(&mut self.language);
        self.is_manual = is_manual;

        let gone: Vec<_> =
            self.shown.keys().copied().filter(|&window| state.containers().get(window).is_none()).collect();
        for window in gone {
            self.shown.remove(&window);
            stage.close(&copy_of(WINDOW, window));
            stage.change(&format!("{DATA}.{window}"), Value::Nil);
        }
        let mut orders = Vec::new();
        for container in state.containers().iter() {
            let (window, name) = (container.window, copy_of(WINDOW, container.window));
            match self.shown.get_mut(&window) {
                Some(shown) => {
                    if !stage.interface.is_open(&name) && !shown.is_closing {
                        shown.is_closing = true;
                        orders.push(Order::CloseContainer(window));
                    }
                    if shown.is_closing || (shown.told == *container && !is_new) {
                        continue;
                    }
                    shown.told.clone_from(container);
                    show(shown, files, is_manual, left, stage);
                }
                None => {
                    let rows = container.items.len().div_ceil(SLOTS_IN_ROW);
                    let first_height = FRAME + rows * SLOT + footer(container) + TOP + BOTTOM;
                    let shown = Shown { told: container.clone(), first_height, is_closing: false };
                    show(&shown, files, is_manual, left, stage);
                    stage.open_window(&name);
                    self.shown.insert(window, shown);
                }
            }
        }
        orders
    }
}

/// What a script asked for, as the server has to be told.
pub fn order_of(command: GameCommand, state: &State) -> Option<Order> {
    Some(match command {
        GameCommand::OpenParent(window) => Order::OpenParent(window),
        GameCommand::TurnPage { window, page } => {
            let container = state.containers().get(window)?;
            let (_, pages) = pages(container);
            let page = page.checked_sub(1)?;
            if usize::from(page) >= pages {
                return None;
            }
            Order::TurnPage { window, first: page.saturating_mul(container.capacity.into()), filter: container.filter }
        }
        GameCommand::Filter { window, filter } => Order::TurnPage { window, first: 0, filter },
        GameCommand::Sort { window, by, containers_first, nested } => {
            Order::Sort { window, by, containers_first, nested }
        }
        GameCommand::Distribute { window, nested } => Order::Distribute { window, nested },
        GameCommand::LootNearby => Order::LootNearby,
        _ => return None,
    })
}

fn choice(name: &str) -> String {
    format!("layout.{PART}.{name}")
}

fn choices(stage: &Stage) -> Table {
    let names = CHOICES.into_iter().chain(SILENT);
    names.map(|name| (name.to_owned(), Kind::Boolean(stage.is_true(&choice(name))))).collect()
}

fn footer(container: &Container) -> usize {
    if container.has_pages { FOOTER } else { 0 }
}

/// The page that is shown and how many there are.
fn pages(container: &Container) -> (usize, usize) {
    let size = usize::from(container.capacity.max(1));
    let last = usize::from(container.total).saturating_sub(1) / size;
    (usize::from(container.first) / size + 1, last + 1)
}

fn show(shown: &Shown, files: &Appearances, is_manual: bool, left: Left, stage: &mut Stage) {
    let container = &shown.told;
    let now = Instant::now();
    let number = |number: usize| Value::Number(number as f64);
    let capacity = usize::from(container.capacity);
    let item = |item: &Item| {
        // ASSUMED(15.40): the time of what is kept does not run.
        let mut value = described(&(item.clone(), now), files, now, left);
        if let (Value::Map(parts), Some((mark, hint))) = (&mut value, mark_of(item, stage)) {
            parts.insert("mark".into(), mark.into());
            parts.insert("mark-hint".into(), hint.into());
            let is_counted = parts.get("count").is_some_and(Value::is_true);
            parts.insert("counted".into(), is_counted.into());
        }
        value
    };
    let mut items: Vec<_> = container.items.iter().map(item).collect();
    items.resize(capacity.max(items.len()), Value::Nil);
    let whole = SLOT + footer(container) + FRAME;
    let rows = capacity.div_ceil(SLOTS_IN_ROW).max(1);
    let (page, pages) = pages(container);
    // Where a thing goes when it is left over no other.
    let place = if is_manual { container.items.len() } else { 0 };
    let marker = (place < capacity).then(|| {
        let (left, top) = (LEFT + place % SLOTS_IN_ROW * SLOT, TOP + place / SLOTS_IN_ROW * SLOT);
        Value::map([("left", number(left)), ("top", number(top))])
    });
    let filters = container
        .filters
        .iter()
        .map(|(id, name)| Value::map([("id", u32::from(*id).into()), ("text", name.clone().into())]));
    let has_menu = !container.filters.is_empty() || container.can_sort || container.can_distribute;
    let menu_hint = match container.filters.is_empty() {
        true => Value::Nil,
        false => stage.interface.translate("container.filter", &[]).into(),
    };
    let value = Value::map([
        ("number", u32::from(container.window).into()),
        ("name", title(&container.name).into()),
        ("thing", described(&(container.item.clone(), now), files, now, left)),
        ("items", Value::List(items)),
        ("fixed", (!container.can_change).into()),
        ("has-parent", container.has_parent.into()),
        ("has-search", container.has_search.into()),
        ("has-menu", has_menu.into()),
        ("menu-hint", menu_hint),
        ("can-sort", container.can_sort.into()),
        ("can-distribute", container.can_distribute.into()),
        ("is-manual", (container.can_sort && is_manual).into()),
        ("has-pages", container.has_pages.into()),
        ("page", number(page)),
        ("pages", number(pages)),
        ("has-before", (page > 1).into()),
        ("has-after", (page < pages).into()),
        ("may-have-more", (container.total == UNCOUNTED).into()),
        ("filter", u32::from(container.filter).into()),
        ("filters", Value::List(filters.collect())),
        ("marker", marker.unwrap_or_default()),
        ("least-height", number(whole + TOP)),
        ("first-height", number(shown.first_height.max(whole + TOP))),
        ("most-height", number(whole + (rows - 1) * SLOT + TOP + BOTTOM)),
    ]);
    stage.change(&format!("{DATA}.{}", container.window), value);
}

/// The name of a thing is not written as a title.
pub fn title(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What the corner of a slot tells about the thing, and in words.
fn mark_of(item: &Item, stage: &Stage) -> Option<(&'static str, String)> {
    let text = |key: &str| stage.interface.translate(&format!("container.{key}"), &[]);
    if item.packed > 0 {
        return Some(("packed", text("packed")));
    }
    let list = |title: &str, kinds: u32| {
        let own = KINDS.iter().enumerate().filter(|(bit, _)| kinds >> bit & 1 == 1);
        let names: Vec<_> = own.map(|(_, name)| text(&format!("kinds.{name}"))).collect();
        (!names.is_empty()).then(|| format!("{}\n{}", text(title), names.join("\n")))
    };
    // ASSUMED(15.40): one explanation has both lists, the one of the loot first.
    let lists: Vec<_> = [list("gathers", item.gathers), list("gives", item.gives)].into_iter().flatten().collect();
    (!lists.is_empty()).then(|| ("managed", lists.join("\n\n")))
}

#[cfg(test)]
mod tests;
