// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The things that the player waits for: which creatures left them, and how many since they are followed.

use std::collections::VecDeque;

use kinetix_assets::{Appearances, Flags};
use kinetix_protocol::{Item, Outfit};
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use super::choices::target;
use crate::layouts::Layouts;
use crate::stage::Stage;

const DATA: &str = "analysers.drops";
/// Where the things that a character follows are kept.
const PART: &str = "drops";
/// What the menu of the window takes away. Zero for all of them.
const LEAVE: &str = "cyclopedia-choice.leave-drop";
/// The page of a thing in the Cyclopedia also says whether it is followed, and changes it.
const PAGE: &str = "cyclopedia.items.number";
const PAGE_FOLLOWS: &str = "cyclopedia-choice.items.is-followed";
const PAGE_IS_FULL: &str = "cyclopedia.items.is-followed-full";
// ASSUMED(15.40): the official client has a limit, which was not read.
const MOST: usize = 100;
/// Creatures that are seen below each thing.
const MOST_SEEN: usize = 50;
/// Seconds that a creature stays below what it left, and that a thing which only came for its worth stays at all.
const SEEN_FOR: i64 = 45;
const FOLLOWED_FOR: i64 = 120;

#[derive(Debug, Clone, PartialEq)]
struct Drop {
    who: String,
    look: Outfit,
    count: u64,
    at: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Followed {
    item: u16,
    since: i64,
    last: i64,
    count: u64,
    /// The player chose it. The others came for what they are worth, and go away by themselves.
    is_chosen: bool,
    drops: VecDeque<Drop>,
}

impl Followed {
    fn new(item: u16, now: i64, is_chosen: bool) -> Self {
        Self { item, since: now, last: now, count: 0, is_chosen, drops: VecDeque::new() }
    }
}

/// What the window was last made with.
#[derive(Debug, PartialEq)]
struct Given {
    prices: u32,
    language: String,
}

#[derive(Default)]
pub struct Drops {
    all: Vec<Followed>,
    /// The thing in the page of the Cyclopedia, and whether it was followed.
    page: Option<(u16, bool)>,
    given: Option<Given>,
}

impl Drops {
    pub fn open(layouts: &Layouts) -> Self {
        let kept = layouts.read_own(PART);
        let rows = kept.as_ref().and_then(|kept| kept.get("followed")?.as_array()).into_iter().flatten();
        let mut all = Vec::<Followed>::new();
        for row in rows {
            let number = |name: &str| row.get(name).and_then(Kind::as_integer).filter(|number| *number >= 0);
            let item = number("item").and_then(|item| u16::try_from(item).ok()).filter(|item| *item > 0);
            let Some(item) = item.filter(|item| all.len() < MOST && all.iter().all(|known| known.item != *item)) else {
                continue;
            };
            let count = number("count").unwrap_or_default().unsigned_abs();
            all.push(Followed { count, ..Followed::new(item, number("since").unwrap_or_default(), true) });
        }
        Self { all, page: None, given: None }
    }

    fn keep(&self, layouts: &Layouts) {
        let whole = |number: u64| Kind::Integer(i64::try_from(number).unwrap_or(i64::MAX));
        let rows = self.all.iter().filter(|followed| followed.is_chosen).map(|followed| {
            let row = [
                ("item", i64::from(followed.item).into()),
                ("since", followed.since.into()),
                ("count", whole(followed.count)),
            ];
            Kind::Table(row.map(|(name, value)| (name.to_owned(), value)).into_iter().collect())
        });
        let rows: Vec<_> = rows.collect();
        let kept = Table::from_iter([("followed".to_owned(), Kind::Array(rows.clone()))]);
        layouts.keep_own(PART, (!rows.is_empty()).then_some(Kind::Table(kept)));
    }

    /// What a creature left. Returns what the player has to read about it.
    pub fn hear(
        &mut self,
        (who, look, left): (&str, &Outfit, &[Item]),
        now: i64,
        has_premium: bool,
        stage: &Stage,
        layouts: &Layouts,
    ) -> Option<String> {
        let (prices, files) = (&stage.prices, &stage.prices.files);
        let least = if has_premium { target(stage, "drops.least") } else { 0.0 };
        let mut names = Vec::new();
        let mut is_chosen = false;
        for thing in left {
            let item = prices.page_of(thing.id);
            let is_known = self.all.iter().any(|followed| followed.item == item);
            if !is_known && least > 0.0 && prices.of_loot(item) as f64 > least && self.all.len() < MOST {
                self.all.push(Followed::new(item, now, false));
            }
            let Some(followed) = self.all.iter_mut().find(|followed| followed.item == item) else { continue };
            // For the others it says which liquid they have.
            let is_pile = files.object(thing.id).is_some_and(|object| object.flags.has(Flags::COUNTED));
            let count = if is_pile { thing.amount.max(1).into() } else { 1 };
            followed.count = followed.count.saturating_add(count);
            followed.last = now;
            if followed.drops.len() >= MOST_SEEN {
                followed.drops.pop_front();
            }
            followed.drops.push_back(Drop { who: who.to_owned(), look: *look, count, at: now });
            is_chosen |= followed.is_chosen;
            names.push(format!("{{{}|{}}}", thing.id, files.name(item)));
        }
        if names.is_empty() {
            return None;
        }
        if is_chosen {
            self.keep(layouts);
        }
        self.given = None;
        let words = [("items", names.join(", ").into()), ("creature", who.into())];
        Some(stage.interface.translate("analysers.drops.found", &words))
    }

    fn follow(&mut self, item: u16, now: i64, layouts: &Layouts) {
        if let Some(known) = self.all.iter_mut().find(|followed| followed.item == item) {
            known.is_chosen = true;
        } else if self.all.len() < MOST {
            self.all.push(Followed::new(item, now, true));
        } else {
            return;
        }
        self.given = None;
        self.keep(layouts);
    }

    fn leave(&mut self, item: u16, layouts: &Layouts) {
        self.all.retain(|followed| item > 0 && followed.item != item);
        self.given = None;
        self.keep(layouts);
    }

    fn is_chosen(&self, item: u16) -> bool {
        self.all.iter().any(|followed| followed.item == item && followed.is_chosen)
    }

    pub fn update(&mut self, now: i64, stage: &mut Stage, layouts: &Layouts) {
        if let Some(item) = stage.number(LEAVE) {
            stage.change(LEAVE, Value::Nil);
            self.leave(item as u16, layouts);
        }
        self.follow_page(now, stage, layouts);
        let before = self.seen();
        self.all.retain(|followed| followed.is_chosen || now - followed.last <= FOLLOWED_FOR);
        for followed in &mut self.all {
            followed.drops.retain(|drop| now - drop.at <= SEEN_FOR);
        }
        let given = Given { prices: stage.prices.changes, language: stage.interface.language().to_owned() };
        if before != self.seen() || self.given.as_ref() != Some(&given) {
            self.given = Some(given);
            self.show(stage);
        }
    }

    fn seen(&self) -> (usize, usize) {
        (self.all.len(), self.all.iter().map(|followed| followed.drops.len()).sum())
    }

    fn follow_page(&mut self, now: i64, stage: &mut Stage, layouts: &Layouts) {
        let Some(item) = stage.number(PAGE).map(|item| item as u16) else {
            self.page = None;
            return;
        };
        let was = self.is_chosen(item);
        if self.page == Some((item, was)) && stage.is_true(PAGE_FOLLOWS) != was {
            if was { self.leave(item, layouts) } else { self.follow(item, now, layouts) }
        }
        let is_chosen = self.is_chosen(item);
        let is_full = !is_chosen && self.all.len() >= MOST;
        for (path, value) in [(PAGE_FOLLOWS, is_chosen), (PAGE_IS_FULL, is_full)] {
            if stage.value(path) != Value::Bool(value) {
                stage.change(path, value.into());
            }
        }
        self.page = Some((item, is_chosen));
    }

    fn show(&self, stage: &mut Stage) {
        let prices = stage.prices.clone();
        let row = |followed: &Followed| {
            let drops = followed.drops.iter().map(|drop| {
                Value::map([
                    ("who", drop.who.as_str().into()),
                    ("look", worn(&drop.look)),
                    ("count", (drop.count as f64).into()),
                    ("at", written(drop.at).into()),
                ])
            });
            Value::map([
                ("number", u32::from(followed.item).into()),
                ("thing", Value::map([("id", u32::from(followed.item).into())])),
                ("name", name(followed.item, &prices.files).into()),
                ("worth", (prices.of_loot(followed.item) as f64).into()),
                ("count", (followed.count as f64).into()),
                ("since", written(followed.since).into()),
                ("drops", Value::List(drops.collect())),
            ])
        };
        stage.change(DATA, Value::List(self.all.iter().map(row).collect()));
    }
}

fn name(item: u16, files: &Appearances) -> String {
    let name = files.name(item);
    if name.is_empty() { format!("#{item}") } else { name.to_owned() }
}

fn worn(look: &Outfit) -> Value {
    if look.look == 0 {
        return Value::map([("id", u32::from(look.item).into())]);
    }
    Value::map([
        ("outfit", u32::from(look.look).into()),
        ("colors", Value::List(look.colors.map(|color| u32::from(color).into()).into())),
        ("addons", u32::from(look.addons).into()),
    ])
}

// ASSUMED(15.40): the official client writes it as the computer is set to.
fn written(at: i64) -> String {
    let at = jiff::Timestamp::from_second(at).unwrap_or_default().to_zoned(jiff::tz::TimeZone::system());
    at.strftime("%Y-%m-%d, %H:%M:%S").to_string()
}
