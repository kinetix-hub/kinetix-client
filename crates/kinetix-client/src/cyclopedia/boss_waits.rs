// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How long it is until each boss can be fought again, at the side.

use kinetix_assets::Races;
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use super::{bestiary, number};
use crate::layouts::Layouts;
use crate::stage::Stage;

pub const WINDOW: &str = "boss-cooldowns";
const DATA: &str = "boss-cooldowns";
/// What the player chose. Only how they are sorted stays for the next time.
const LAYOUT: &str = "layout.boss-cooldowns";
const PART: &str = "boss-cooldowns";
const BY_NAME: &str = "name";
// ASSUMED(15.40): how the official client sorts them at first.
const BY_TIME: &str = "cooldown";
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// How long one boss has to be waited for, and how this is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wait {
    pub race: u16,
    left: u64,
    text: String,
}

impl Wait {
    /// What the other windows show of it.
    pub fn shown(&self) -> Value {
        Value::map([("is-over", (self.left == 0).into()), ("text", self.text.as_str().into())])
    }
}

#[derive(Default)]
pub struct BossWaits {
    /// Since 1970, in seconds, when each wait ends.
    ends: Vec<(u16, u64)>,
    waits: Vec<Wait>,
    by_name: bool,
    search: String,
    greets: bool,
    /// The second in which the waits were counted.
    counted: u64,
    is_stale: bool,
}

/// Seconds are only told in the last hour.
pub(super) fn written(left: u64, stage: &Stage) -> String {
    let part = |amount: u64| Value::Number(amount as f64);
    let minutes = left / MINUTE;
    let (key, amounts) = match left {
        0 => ("none", [0; 3]),
        1..MINUTE => ("seconds", [left, 0, 0]),
        MINUTE..=HOUR if left.is_multiple_of(MINUTE) => ("minutes", [minutes, 0, 0]),
        MINUTE..=HOUR => ("minutes-seconds", [minutes, left % MINUTE, 0]),
        _ if minutes <= 24 * 60 => ("hours", [minutes / 60, minutes % 60, 0]),
        _ => ("days", [minutes / 1440, minutes % 1440 / 60, minutes % 60]),
    };
    let [first, second, third] = amounts.map(part);
    let amounts = [("first", first), ("second", second), ("third", third)];
    stage.interface.translate(&format!("boss-cooldowns.left.{key}"), &amounts)
}

impl BossWaits {
    pub fn hear(&mut self, ends: &[(u16, u64)]) {
        self.ends = ends.to_vec();
        self.is_stale = true;
    }

    pub fn open(&mut self, layouts: &Layouts) {
        let kept = layouts.read_own(PART);
        self.by_name = kept.as_ref().and_then(|kept| kept.get("order")?.as_str()) == Some(BY_NAME);
        (self.greets, self.is_stale) = (true, true);
    }

    pub fn close(stage: &mut Stage) {
        for path in [DATA, LAYOUT] {
            stage.change(path, Value::Nil);
        }
    }

    pub fn of(&self, race: u16) -> Option<&Wait> {
        self.waits.iter().find(|wait| wait.race == race)
    }

    /// Whether something still has to be counted.
    pub fn counts(&self) -> bool {
        self.waits.iter().any(|wait| wait.left > 0)
    }

    /// Tells whether any of them is written in another way now.
    pub fn update(&mut self, now: u64, races: &Races, stage: &mut Stage, layouts: &Layouts) -> bool {
        if std::mem::take(&mut self.greets) {
            let order = if self.by_name { BY_NAME } else { BY_TIME };
            stage.change(LAYOUT, Value::map([("order", order.into()), ("search", "".into())]));
        }
        let by_name = stage.text(&format!("{LAYOUT}.order")) == BY_NAME;
        if by_name != self.by_name {
            (self.by_name, self.is_stale) = (by_name, true);
            let order = if by_name { BY_NAME } else { BY_TIME };
            let kept = Table::from_iter([("order".to_owned(), Kind::String(order.to_owned()))]);
            layouts.keep_own(PART, Some(Kind::Table(kept)));
        }
        let search = stage.text(&format!("{LAYOUT}.search")).trim().to_lowercase();
        if search != self.search {
            (self.search, self.is_stale) = (search, true);
        }
        if !self.is_stale && self.counted == now {
            return false;
        }
        self.counted = now;
        let wait = |&(race, end): &(u16, u64)| {
            let left = end.saturating_sub(now);
            Wait { race, left, text: written(left, stage) }
        };
        let waits: Vec<_> = self.ends.iter().map(wait).collect();
        let is_same = waits.iter().map(|wait| &wait.text).eq(self.waits.iter().map(|wait| &wait.text));
        self.waits = waits;
        if !std::mem::take(&mut self.is_stale) && is_same {
            return false;
        }
        self.show(races, stage);
        true
    }

    /// The ones without a wait come last.
    fn show(&self, races: &Races, stage: &mut Stage) {
        let named = |wait: &Wait| races.find(wait.race).map_or("", |race| &*race.name);
        let mut shown: Vec<_> =
            self.waits.iter().filter(|wait| named(wait).to_lowercase().contains(&self.search)).collect();
        shown.sort_by_key(|wait| {
            let time = if self.by_name { (false, 0) } else { (wait.left == 0, wait.left) };
            (time, named(wait), wait.race)
        });
        let row = |wait: &Wait| {
            let race = races.find(wait.race);
            Value::map([
                ("number", number(wait.race)),
                ("name", bestiary::name(race, wait.race)),
                ("look", bestiary::look(race, false)),
                ("left", wait.text.as_str().into()),
                ("waits", (wait.left > 0).into()),
            ])
        };
        let rows = shown.into_iter().map(row).collect();
        let shown = [("has-any", (!self.waits.is_empty()).into()), ("rows", Value::List(rows))];
        stage.change(DATA, Value::map(shown));
    }
}
