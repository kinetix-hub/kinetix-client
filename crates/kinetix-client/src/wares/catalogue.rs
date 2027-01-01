// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The list where a thing is chosen in the search of the locker and in the market, by its kind or by its name.

use std::collections::BTreeMap;

use kinetix_assets::{Appearance, Appearances};
use kinetix_core::ItemParts;
use kinetix_state::State;
use kinetix_ui::Value;

use super::{ALL, Filter, buyers, kinds, listed, vocation};
use crate::stage::Stage;
use crate::stash::thing;

/// Things that are seen at once. The search finds the others.
const MOST_SHOWN: usize = 1_200;
const MOST_CLASS: u8 = 4;
const MOST_TIER: u8 = 10;
const HANDS: [&str; 2] = ["one-handed", "two-handed"];

/// How many of each type and tier there are.
pub type Stock = BTreeMap<(u16, u8), u16>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    filter: Filter,
    tier: Option<u8>,
    only_stored: bool,
    language: String,
}

pub struct Catalogue {
    /// What the window shows, and what the player does in it.
    data: &'static str,
    choice: &'static str,
    /// Also what nobody can sell in the market.
    has_everything: bool,
    given: Option<Given>,
    /// What the place beside the search shows.
    picked: Option<(u16, u8, u16)>,
}

pub fn has_tier(id: u16, files: &Appearances) -> bool {
    files.object(id).is_some_and(|object: &Appearance| object.parts.has(ItemParts::TIER))
}

impl Catalogue {
    pub fn new(data: &'static str, choice: &'static str) -> Self {
        Self { data, choice, has_everything: false, given: None, picked: None }
    }

    /// The list of the Cyclopedia, where each thing with a page of its own is.
    pub fn of_everything(data: &'static str, choice: &'static str) -> Self {
        Self { has_everything: true, ..Self::new(data, choice) }
    }

    /// How many there are is only said where the character may have some.
    fn place_of(&self, id: u16, tier: u8, amount: u16) -> Value {
        if self.has_everything { Value::map([("id", u32::from(id).into())]) } else { thing(id, tier, amount.into()) }
    }

    /// Nothing is chosen yet.
    pub fn begin(&mut self, stage: &mut Stage) {
        self.given = None;
        let choice = [("search", ""), ("buyer", ""), ("class", "all"), ("tier", "all"), ("kind", "")];
        stage.change(self.choice, Value::map(choice.map(|(name, value)| (name, value.into()))));
    }

    /// The thing that is chosen, with its tier when it may have one.
    pub fn chosen(&self, files: &Appearances, stage: &Stage) -> Option<(u16, Option<u8>)> {
        let chosen = stage.text(&format!("{}.chosen", self.choice));
        let (id, tier) = chosen.split_once(':')?;
        let (id, tier) = (id.parse().ok()?, tier.parse().ok()?);
        Some((id, has_tier(id, files).then_some(tier)))
    }

    /// Shows the list again when something of it changed.
    pub fn show(&mut self, is_new: bool, stock: &Stock, state: &State, files: &Appearances, stage: &mut Stage) {
        let path = |name: &str| format!("{}.{name}", self.choice);
        let is_on = |name: &str, stage: &Stage| stage.is_true(&path(name));
        if HANDS.iter().all(|name| is_on(name, stage)) {
            // A weapon is for one hand or for both: the last choice counts.
            let before = self.given.as_ref().is_some_and(|given| given.filter.one_handed);
            stage.change(&path(if before { "one-handed" } else { "two-handed" }), false.into());
        }
        let text = |name: &str| stage.text(&path(name));
        let search = text("search").trim().to_lowercase();
        let kind = text("kind");
        let filter = Filter {
            // ASSUMED(15.40): what is written is looked for in every kind.
            kind: if search.is_empty() { kind.clone() } else { ALL.into() },
            buyer: text("buyer"),
            level: is_on("level", stage).then(|| state.player().level),
            vocation: is_on("vocation", stage).then(|| vocation(state.standing().vocation)),
            one_handed: is_on("one-handed", stage),
            two_handed: is_on("two-handed", stage),
            class: text("class").parse().ok(),
            search,
        };
        let given = Given {
            filter,
            tier: text("tier").parse().ok(),
            only_stored: is_on("only-stored", stage),
            language: stage.interface.language().to_owned(),
        };
        let shown = |name: &str| format!("{}.{name}", self.data);
        if self.given.as_ref().is_none_or(|before| before.language != given.language) {
            let numbers = |most: u8| ["all".to_owned()].into_iter().chain((0..=most).map(|number| number.to_string()));
            stage.change(&shown("kinds"), listed(kinds(self.has_everything, stage)));
            stage.change(&shown("buyers"), buyers(files));
            stage.change(&shown("classes"), listed(numbers(MOST_CLASS)));
            stage.change(&shown("tiers"), listed(numbers(MOST_TIER)));
        }
        // What is written takes the kind away, and the other way around.
        let was_searching = self.given.as_ref().is_some_and(|before| !before.filter.search.is_empty());
        if !given.filter.search.is_empty() && !kind.is_empty() {
            stage.change(&path(if was_searching { "search" } else { "kind" }), "".into());
            if was_searching {
                return self.show(true, stock, state, files, stage);
            }
        }
        let picked = self.chosen(files, stage).map(|(id, tier)| (id, tier.unwrap_or_default()));
        let picked = picked.map(|(id, tier)| (id, tier, stock.get(&(id, tier)).copied().unwrap_or_default()));
        if self.picked != picked || self.given.is_none() {
            let shown_thing = picked.map(|(id, tier, amount)| self.place_of(id, tier, amount));
            stage.change(&shown("picked"), shown_thing.unwrap_or_default());
            stage.change(&shown("picked-name"), picked.map(|(id, ..)| files.name(id)).unwrap_or_default().into());
            self.picked = picked;
        }
        if !is_new && self.given.as_ref() == Some(&given) {
            return;
        }
        let has_arms = given.filter.has_arms();
        stage.change(&shown("has-arms"), has_arms.into());
        if !has_arms && (given.filter.one_handed || given.filter.two_handed) {
            HANDS.iter().for_each(|name| stage.change(&path(name), false.into()));
            return self.show(is_new, stock, state, files, stage);
        }
        let rows = rows(&given, self.has_everything, stock, files);
        let hidden = rows.len().saturating_sub(MOST_SHOWN);
        let rows = rows.into_iter().take(MOST_SHOWN).map(|(id, tier, amount)| {
            Value::map([
                ("key", format!("{id}:{tier}").into()),
                ("number", u32::from(id).into()),
                ("name", files.name(id).into()),
                ("tier", u32::from(tier).into()),
                ("units", u32::from(amount).into()),
                ("is-empty", (amount == 0).into()),
                ("thing", self.place_of(id, tier, amount)),
            ])
        });
        stage.change(&shown("things"), Value::List(rows.collect()));
        stage.change(&shown("hidden"), if hidden > 0 { (hidden as u32).into() } else { Value::Nil });
        self.given = Some(given);
    }
}

fn rows(given: &Given, has_everything: bool, stock: &Stock, files: &Appearances) -> Vec<(u16, u8, u16)> {
    let mut all = stock.clone();
    if !given.only_stored {
        let marketed = files.marketed().map(|(id, _)| id).filter(|_| !has_everything);
        for id in marketed.chain(files.with_page().filter(|_| has_everything)) {
            let tier = given.tier.filter(|_| has_tier(id, files));
            all.entry((id, tier.unwrap_or_default())).or_default();
        }
    }
    let is_seen =
        |&(id, tier): &(u16, u8)| given.tier.is_none_or(|wanted| wanted == tier) && given.filter.allows(id, files);
    let mut rows: Vec<_> = all.into_iter().filter(|(one, _)| is_seen(one)).collect();
    rows.sort_by_cached_key(|((id, tier), _)| (files.name(*id).to_lowercase(), *id, *tier));
    rows.into_iter().map(|((id, tier), amount)| (id, tier, amount)).collect()
}
