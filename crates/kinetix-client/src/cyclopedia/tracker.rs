// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The creatures, and the bosses, that stay in sight at the side while the character hunts them. The server keeps which
//! ones.

use std::cmp::Ordering;

use kinetix_assets::Races;
use kinetix_protocol::{BeastNews, BeastRequest, FollowedBeast};
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use super::boss_waits::{BossWaits, Wait};
use super::{beast_page, bestiary, number, taken};
use crate::layouts::Layouts;
use crate::stage::Stage;

// ASSUMED(15.40): how the official client sorts them at first.
const ORDERS: [&str; 3] = ["remaining", "name", "percent"];
/// As many as the official client follows.
const MOST: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Sorting {
    order: usize,
    is_backwards: bool,
}

pub struct Tracker {
    is_of_bosses: bool,
    /// Its window, its data and what the player chose, which stays for the next time, are all named like this.
    name: &'static str,
    layout: &'static str,
    /// Where the window puts the one that is let go.
    leave: &'static str,
    all: Vec<FollowedBeast>,
    sorting: Sorting,
    greets: bool,
    is_stale: bool,
    /// How often it was told which ones there are.
    changes: u32,
}

fn goal(beast: &FollowedBeast) -> u32 {
    beast.kills.steps.last().copied().unwrap_or_default().into()
}

fn remaining(beast: &FollowedBeast) -> u32 {
    goal(beast).saturating_sub(beast.kills.done)
}

/// Which one is nearer to its end, without fractions.
fn by_percent(one: &FollowedBeast, other: &FollowedBeast) -> Ordering {
    let share = |beast: &FollowedBeast, of: &FollowedBeast| {
        u64::from(beast.kills.done.min(goal(beast))) * u64::from(goal(of).max(1))
    };
    share(one, other).cmp(&share(other, one))
}

impl Tracker {
    fn named(is_of_bosses: bool, [name, layout, leave]: [&'static str; 3]) -> Self {
        let (all, sorting) = (Vec::new(), Sorting::default());
        Self { is_of_bosses, name, layout, leave, all, sorting, greets: false, is_stale: false, changes: 0 }
    }

    pub fn of_beasts() -> Self {
        Self::named(false, ["bestiary-tracker", "layout.bestiary-tracker", "leave"])
    }

    pub fn of_bosses() -> Self {
        Self::named(true, ["bosstiary-tracker", "layout.bosstiary-tracker", "leave-boss"])
    }

    pub fn hear(&mut self, news: &BeastNews) {
        if let BeastNews::Followed { bosses, all } = news
            && *bosses == self.is_of_bosses
        {
            self.all.clone_from(all);
            self.is_stale = true;
            self.changes = self.changes.wrapping_add(1);
        }
    }

    pub fn changes(&self) -> u32 {
        self.changes
    }

    pub fn refresh(&mut self) {
        self.is_stale = true;
    }

    pub fn open(&mut self, layouts: &Layouts) {
        let kept = layouts.read_own(self.name);
        let order = kept.as_ref().and_then(|kept| kept.get("order")?.as_str());
        let order = order.and_then(|order| ORDERS.iter().position(|name| *name == order)).unwrap_or_default();
        let is_backwards = kept.as_ref().and_then(|kept| kept.get("backwards")?.as_bool()).unwrap_or_default();
        self.sorting = Sorting { order, is_backwards };
        (self.greets, self.is_stale) = (true, true);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        for path in [self.name, self.layout] {
            stage.change(path, Value::Nil);
        }
    }

    pub fn follows(&self, race: u16) -> bool {
        self.all.iter().any(|beast| beast.race == race)
    }

    pub fn is_full(&self) -> bool {
        self.all.len() >= MOST
    }

    pub fn update(
        &mut self,
        races: &Races,
        waits: &BossWaits,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Option<BeastRequest> {
        if std::mem::take(&mut self.greets) {
            let order = ORDERS.get(self.sorting.order).copied().unwrap_or_default();
            let chosen = [("order", order.into()), ("backwards", self.sorting.is_backwards.into())];
            stage.change(self.layout, Value::map(chosen));
        }
        let order = stage.text(&format!("{}.order", self.layout));
        let sorting = Sorting {
            order: ORDERS.iter().position(|name| *name == order).unwrap_or_default(),
            is_backwards: stage.is_true(&format!("{}.backwards", self.layout)),
        };
        if sorting != self.sorting {
            (self.sorting, self.is_stale) = (sorting, true);
            let kept = [("order", Kind::String(order)), ("backwards", Kind::Boolean(sorting.is_backwards))];
            layouts.keep_own(
                self.name,
                Some(Kind::Table(Table::from_iter(kept.map(|(name, kind)| (name.to_owned(), kind))))),
            );
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(races, waits, stage);
        }
        let race = taken(stage, self.leave)?;
        self.follows(race).then_some(BeastRequest::Follow { race, on: false })
    }

    fn show(&mut self, races: &Races, waits: &BossWaits, stage: &mut Stage) {
        let named = |beast: &FollowedBeast| races.find(beast.race).map(|race| &*race.name);
        let Sorting { order, is_backwards } = self.sorting;
        self.all.sort_by(|one, other| {
            let sorted = match order {
                1 => named(one).cmp(&named(other)),
                2 => by_percent(one, other),
                _ => remaining(one).cmp(&remaining(other)),
            };
            let sorted = if is_backwards { sorted.reverse() } else { sorted };
            sorted.then_with(|| named(one).cmp(&named(other)))
        });
        let row = |beast: &FollowedBeast| {
            let race = races.find(beast.race);
            Value::map([
                ("number", number(beast.race)),
                ("name", bestiary::name(race, beast.race)),
                ("look", bestiary::look(race, false)),
                ("wait", waits.of(beast.race).map_or(Value::Nil, Wait::shown)),
                ("kills", beast_page::kills(beast.kills, beast.is_done)),
            ])
        };
        stage.change(self.name, Value::map([("rows", Value::List(self.all.iter().map(row).collect()))]));
    }
}
