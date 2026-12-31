// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player chose for one of the lists: who is not in it, and in which order the others are.

use std::cmp::Ordering;

use kinetix_core::Position;
use kinetix_protocol::Kind;
use kinetix_state::Creature;
use kinetix_ui::Value;
use toml::{Table, Value as Toml};

use super::distance;

/// Who can be hidden, in the two rows of buttons.
pub const FILTERS: [&[&str]; 2] = [
    &["players", "knights", "paladins", "druids", "sorcerers", "monks", "summons"],
    &["npcs", "monsters", "non-skulled", "party", "own-guild"],
];
/// Backwards with `-` before it. The first is the one of a new list.
const ORDERS: [&str; 4] = ["age", "distance", "health", "name"];
const LONGEST_NAME: usize = 64;
/// The mark of who is in the guild of the player.
const OWN_GUILD: u8 = 4;
/// The marks of who is in the party of the player.
const IN_PARTY: std::ops::RangeInclusive<u8> = 3..=10;

/// By what, and whether it is backwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort(&'static str, bool);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub is_open: bool,
    pub name: String,
    pub has_filters: bool,
    pub hidden: Vec<&'static str>,
    pub sort: Sort,
    /// The one before it, for who is equal.
    pub before: Sort,
}

impl Default for List {
    fn default() -> Self {
        let sort = Sort(ORDERS[0], false);
        Self { is_open: true, name: String::new(), has_filters: false, hidden: Vec::new(), sort, before: sort }
    }
}

impl Sort {
    fn named(name: &str) -> Self {
        let (name, is_backwards) = name.strip_prefix('-').map_or((name, false), |name| (name, true));
        Self(ORDERS.into_iter().find(|known| *known == name).unwrap_or(ORDERS[0]), is_backwards)
    }

    fn name(self) -> String {
        format!("{}{}", if self.1 { "-" } else { "" }, self.0)
    }
}

impl List {
    /// It comes from a file that anyone can change, so that what makes no sense is as in a new list.
    pub fn read(value: &Value) -> Self {
        let Value::Map(parts) = value else { return Self::default() };
        let text = |name: &str| match parts.get(name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        let is_on = |name: &str| parts.get(name).is_some_and(Value::is_true);
        let hidden = |name: &&str| matches!(parts.get("hidden"), Some(Value::Map(hidden)) if hidden.get(*name).is_some_and(Value::is_true));
        Self {
            is_open: is_on("open"),
            name: text("name").trim().chars().take(LONGEST_NAME).collect(),
            has_filters: is_on("filters"),
            hidden: FILTERS.into_iter().flatten().copied().filter(hidden).collect(),
            sort: Sort::named(text("sort")),
            before: Sort::named(text("before")),
        }
    }

    pub fn kept(&self) -> Table {
        let hidden = self.hidden.iter().map(|name| ((*name).to_owned(), Toml::Boolean(true)));
        let parts = [
            ("open", self.is_open.into()),
            ("name", self.name.clone().into()),
            ("filters", self.has_filters.into()),
            ("hidden", Toml::Table(hidden.collect())),
            ("sort", self.sort.name().into()),
            ("before", self.before.name().into()),
        ];
        parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()
    }

    pub fn hides(&self, creature: &Creature) -> bool {
        let is_player = matches!(creature.kind, Kind::Player(_));
        self.hidden.iter().any(|hidden| match *hidden {
            "players" => is_player,
            "knights" => creature.kind == Kind::Player(1),
            "paladins" => creature.kind == Kind::Player(2),
            "sorcerers" => creature.kind == Kind::Player(3),
            "druids" => creature.kind == Kind::Player(4),
            "monks" => creature.kind == Kind::Player(5),
            "summons" => matches!(creature.kind, Kind::Servant(_) | Kind::ServantOfOther),
            "npcs" => creature.kind == Kind::Npc,
            "monsters" => creature.kind == Kind::Monster,
            "non-skulled" => is_player && creature.skull == 0,
            "party" => is_player && IN_PARTY.contains(&creature.shield),
            _ => is_player && creature.emblem == OWN_GUILD,
        })
    }
}

/// Which of two creatures comes first. With each one is when it came.
pub fn compare(sort: Sort, one: (u64, &Creature), other: (u64, &Creature), own: Position) -> Ordering {
    let order = match sort.0 {
        "distance" => distance(one.1, own).cmp(&distance(other.1, own)),
        "health" => one.1.health.cmp(&other.1.health),
        "name" => {
            let letters = |creature: &Creature| creature.name.to_lowercase();
            letters(one.1).cmp(&letters(other.1))
        }
        _ => one.0.cmp(&other.0),
    };
    if sort.1 { order.reverse() } else { order }
}
