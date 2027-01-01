// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What it takes to turn a perk into another one and to make it better, and why it cannot be done.

use kinetix_protocol::{PerkWork, ShapedPerk};
use kinetix_ui::Value;

use super::perks::{self, MOST_RANK};
use super::tree::Learned;
use super::words::{Seen, Words};

pub const SHAPE: &str = "perk-shape";
pub const RESHAPE: &str = "perk-reshape";
pub const OPTIONS: &str = "perk-options";

pub const MOST_SHAPED: usize = 2;
/// Levels to reach before the first perk is modified.
const LEAST_LEVELS: usize = 3;
const MODIFY: [u64; MOST_SHAPED] = [250, 1_000];
const RESHAPING: u64 = 250;
const MAXIMISING: u64 = 1;
const OFFERS: u32 = 3;

/// What the player has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Means {
    /// The character is where perks can be changed.
    pub can_edit: bool,
    pub dust: u64,
    /// Lunar Ascension Orbs.
    pub orbs: u64,
}

/// What a work takes: how much, and whether it is paid with orbs.
pub fn cost(work: PerkWork, shaped: usize, rank: u8) -> Option<(u64, bool)> {
    match work {
        PerkWork::Shape => MODIFY.get(shaped).map(|dust| (*dust, false)),
        PerkWork::Refine => (rank < MOST_RANK).then(|| (125 + 75 * u64::from(rank), false)),
        PerkWork::Maximise => (rank < MOST_RANK).then_some((MAXIMISING, true)),
        PerkWork::Reshape => Some((RESHAPING, false)),
        PerkWork::Take(_) | PerkWork::Clear => None,
    }
}

impl Means {
    fn can_pay(&self, (amount, with_orbs): (u64, bool)) -> bool {
        amount <= if with_orbs { self.orbs } else { self.dust }
    }
}

impl Words<'_> {
    fn reasons(&self, all: &[String]) -> String {
        if all.is_empty() {
            return String::new();
        }
        let lines = all.iter().map(|one| format!("• {one}"));
        [self.text("why.title")].into_iter().chain(lines).collect::<Vec<_>>().join("\n")
    }

    /// Why the chosen perk cannot be modified, or its window opened. Empty when it can.
    pub fn why_not(&self, learned: Option<&Learned<'_>>, chosen: Option<(u8, u8)>, means: &Means) -> String {
        let mut all = Vec::new();
        if !means.can_edit {
            all.push(self.text("why.zone"));
        }
        let shaped = learned.and_then(|learned| learned.skill).map_or(&[][..], |skill| &skill.shaped);
        match (learned, chosen) {
            (None, _) => all.push(self.text("none")),
            (Some(_), None) => all.push(self.text("why.no-perk")),
            (Some(_), Some(at)) if shaped.iter().any(|one| one.at == at) => {}
            (Some(learned), Some((level, _))) => {
                let price = cost(PerkWork::Shape, shaped.len(), 0);
                let reached = learned.level();
                let reasons = [
                    (shaped.len() >= MOST_SHAPED, "why.most-shaped", MOST_SHAPED),
                    (usize::from(level) >= reached, "why.level", 0),
                    (reached < LEAST_LEVELS, "why.levels", LEAST_LEVELS),
                    (shaped.len() == 1 && !learned.is_mastered(), "why.mastery", 0),
                    (price.is_some_and(|price| !means.can_pay(price)), "why.dust", 0),
                ];
                let real = reasons.into_iter().filter(|(is_so, ..)| *is_so);
                all.extend(real.map(|(_, key, count)| self.with(key, &[("count", (count as u32).into())])));
            }
        }
        self.reasons(&all)
    }

    /// Why a shaped perk cannot be worked on.
    pub fn why_no_work(&self, work: PerkWork, rank: u8, means: &Means) -> String {
        let reason = match cost(work, 0, rank) {
            _ if !means.can_edit => "why.zone",
            None if work != PerkWork::Clear => "why.most-rank",
            Some(price @ (_, with_orbs)) if !means.can_pay(price) => {
                if with_orbs {
                    "why.orbs"
                } else {
                    "why.dust"
                }
            }
            _ => return String::new(),
        };
        self.reasons(&[self.text(reason)])
    }

    pub fn price(&self, price: Option<(u64, bool)>, means: &Means) -> Value {
        let Some(price) = price else { return Value::Nil };
        let amount = self.interface.number(price.0 as f64);
        Value::map([("text", amount.into()), ("short", (!means.can_pay(price)).into())])
    }

    fn shaped(&self, own: &ShapedPerk) -> Value {
        let perk = perks::option(own.option, own.rank).unwrap_or(super::UNKNOWN);
        self.told(&Seen { perk, rank: Some(own.rank), is_active: true, at: own.at, ..Seen::default() })
    }

    fn at_rank(&self, own: &ShapedPerk, rank: u8) -> String {
        let perk = perks::option(own.option, rank).filter(|_| own.rank < MOST_RANK);
        let about = perk.map(|perk| self.about(&perk));
        let told =
            |about: String| self.with("shape.at-rank", &[("rank", u32::from(rank).into()), ("about", about.into())]);
        about.map(told).unwrap_or_default()
    }

    /// The window where a shaped perk is worked on.
    /// `is_busy` while the last work is not over.
    pub fn shape(&self, own: &ShapedPerk, means: &Means, is_busy: bool) -> Value {
        let work = |work: PerkWork| {
            Value::map([
                ("why", self.why_no_work(work, own.rank, means).into()),
                ("price", self.price(cost(work, 0, own.rank), means)),
            ])
        };
        let rank = |rank: u8| [("count", Value::from(u32::from(rank)))];
        Value::map([
            ("perk", self.shaped(own)),
            ("refine", work(PerkWork::Refine)),
            ("maximise", work(PerkWork::Maximise)),
            ("reshape", work(PerkWork::Reshape)),
            ("refined", self.at_rank(own, own.rank.saturating_add(1)).into()),
            ("maximised", self.at_rank(own, MOST_RANK).into()),
            ("refine-help", self.with("shape.refine-help", &rank(MOST_RANK)).into()),
            ("maximise-help", self.with("shape.maximise-help", &rank(MOST_RANK)).into()),
            ("reshape-help", self.with("shape.reshape-help", &[("count", OFFERS.into())]).into()),
            ("is-busy", is_busy.into()),
            ("dust", (means.dust as f64).into()),
            ("orbs", (means.orbs as f64).into()),
        ])
    }

    /// The window where the perk is changed for one of the offers.
    pub fn reshape(&self, own: &ShapedPerk, offers: &[ShapedPerk]) -> Value {
        let offers = offers
            .iter()
            .zip(0_u32..)
            .map(|(offer, number)| Value::map([("perk", self.shaped(offer)), ("number", number.into())]));
        Value::map([("current", self.shaped(own)), ("offers", Value::List(offers.collect()))])
    }

    /// Everything that a perk can become, with what was typed somewhere in it.
    pub fn options(&self, sought: &str) -> Value {
        let sought = sought.trim().to_lowercase();
        let rows = perks::options().filter_map(|number| {
            let (first, last) = (perks::option(number, 0)?, perks::option(number, MOST_RANK)?);
            let (name, least, most) = (self.name(&first), self.about(&first), self.about(&last));
            let has = |text: &str| text.to_lowercase().contains(&sought);
            if !(has(&name) || has(&least) || has(&most)) {
                return None;
            }
            let perk = self.told(&Seen { perk: first, is_active: true, ..Seen::default() });
            Some(Value::map([("perk", perk), ("least", least.into()), ("most", most.into())]))
        });
        Value::List(rows.collect())
    }
}
