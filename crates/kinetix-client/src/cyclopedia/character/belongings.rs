// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! All that the character has, wherever it is kept.

use kinetix_assets::Appearances;
use kinetix_protocol::Belonging;
use kinetix_ui::Value;

use super::{CHOICE, DATA, number, put};
use crate::stage::Stage;
use crate::stash::thing;

/// Things that are seen at once. The search finds the others.
const MOST_SHOWN: usize = 1_200;
/// Where a thing may be, in the order in which it is told.
const PLACES: [&str; 5] = ["inventory", "stash", "depot", "inbox", "store-inbox"];

#[derive(PartialEq, Clone)]
struct Given {
    /// Which of the places count.
    places: [bool; 5],
    search: String,
}

#[derive(Default)]
pub struct BelongingPage {
    all: Vec<Belonging>,
    /// What the list was last made of.
    given: Option<Given>,
}

fn amounts(one: &Belonging) -> [u32; 5] {
    [one.inventory, one.stash, one.depot, one.inbox, one.store_inbox]
}

impl BelongingPage {
    pub fn hear(&mut self, all: &[Belonging]) {
        (self.all, self.given) = (all.to_vec(), None);
    }

    pub fn update(&mut self, files: &Appearances, stage: &mut Stage) {
        let choice = format!("{CHOICE}.belongings");
        if stage.value(&choice) == Value::Nil {
            // The official page begins with what the character carries.
            let places = PLACES.map(|place| (place, (place == "inventory").into()));
            stage.change(
                &choice,
                Value::map(places.into_iter().chain([("layout", "list".into()), ("search", "".into())])),
            );
        }
        let given = Given {
            places: PLACES.map(|place| stage.is_true(&format!("{choice}.{place}"))),
            search: stage.text(&format!("{choice}.search")).to_lowercase(),
        };
        if self.given.as_ref() != Some(&given) {
            put(stage, &format!("{DATA}.belongings"), self.shown(&given, files));
            self.given = Some(given);
        }
    }

    fn shown(&self, given: &Given, files: &Appearances) -> Value {
        let total = |one: &Belonging| {
            let counted = amounts(one).into_iter().zip(given.places).filter(|(_, counts)| *counts);
            counted.fold(0_u32, |all, (amount, _)| all.saturating_add(amount))
        };
        let mut lines: Vec<_> = self
            .all
            .iter()
            .map(|one| (one, total(one), files.name(one.item)))
            .filter(|(_, total, name)| *total > 0 && name.to_lowercase().contains(&given.search))
            .collect();
        lines.sort_by_cached_key(|(one, _, name)| (name.to_lowercase(), one.tier, one.item));
        let hidden = lines.len().saturating_sub(MOST_SHOWN);
        lines.truncate(MOST_SHOWN);
        let line = |(one, total, name): (&Belonging, u32, &str)| {
            let places = PLACES.into_iter().zip(amounts(one).map(Value::from));
            Value::map([
                ("item", number(one.item)),
                ("name", if name.is_empty() { Value::Nil } else { name.into() }),
                ("total", total.into()),
                ("thing", thing(one.item, one.tier, total)),
                // The list says how many there are in a column of its own.
                ("alone", without_count(thing(one.item, one.tier, total))),
                ("places", Value::map(places)),
            ])
        };
        Value::map([
            ("lines", Value::List(lines.into_iter().map(line).collect())),
            ("hidden", if hidden > 0 { Value::Number(hidden as f64) } else { Value::Nil }),
        ])
    }
}

fn without_count(thing: Value) -> Value {
    let Value::Map(mut parts) = thing else { return thing };
    parts.remove("count");
    Value::Map(parts)
}
