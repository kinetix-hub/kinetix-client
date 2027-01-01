// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The page of the charms: each one, what it costs, the creature that it is for, and the question before any change.

use kinetix_assets::Races;
use kinetix_protocol::{BeastLine, BeastRequest, Charm, CharmBook, CharmTarget};
use kinetix_ui::Value;

use super::charm_kinds::{self, CharmKind};
use super::charm_slots::Slots;
use super::{CHOICE, DATA, Purse, bestiary, number, take, taken};
use crate::stage::Stage;

pub const QUESTION: &str = "charm-question";

/// What the page is made from, besides the charms.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub races: &'a Races,
    pub purse: Purse,
    pub has_premium: bool,
    /// The creature whose page is seen.
    pub creature: Option<&'a BeastLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Improve(Charm),
    Assign { charm: Charm, race: u16 },
    Clear(Charm),
    Reset,
}

#[derive(Default)]
pub struct Charms {
    book: CharmBook,
    shows_minor: bool,
    /// The charm that is chosen among the major ones, and among the minor ones.
    chosen: [Option<u8>; 2],
    /// The creature that is marked, for the chosen charm.
    picked: Option<u16>,
    search: String,
    question: Option<Deed>,
    slots: Slots,
    purse: Purse,
    is_stale: bool,
}

/// What is the same wherever a charm is seen.
pub fn face(charm: &Charm, kind: &CharmKind) -> [(&'static str, Value); 5] {
    [
        ("number", number(charm.number.into())),
        ("name", kind.name.into()),
        ("key", kind.key.into()),
        ("tier", number(charm.tier.into())),
        ("percent", Value::Number(kind.percent(charm.tier))),
    ]
}

/// The charms of one of the two kinds.
pub fn of_kind(book: &CharmBook, is_major: bool) -> impl Iterator<Item = (&Charm, &'static CharmKind)> {
    let known = book.charms.iter().filter_map(|charm| Some((charm, charm_kinds::kind(charm.number)?)));
    known.filter(move |(_, kind)| kind.is_major == is_major)
}

/// A creature has one charm of each kind, and a major one only when everything is known of it.
fn takes(target: &CharmTarget, is_major: bool) -> bool {
    target.charmed != Some(is_major) && !(is_major && target.only_minor)
}

fn why(reasons: &[(bool, &str)]) -> Value {
    let reason = reasons.iter().find(|(is_so, _)| *is_so);
    reason.map_or(Value::Nil, |(_, reason)| format!("charms.why.{reason}").into())
}

impl Charms {
    pub fn hear(&mut self, book: &CharmBook) {
        self.book = book.clone();
        self.slots.forget();
        self.is_stale = true;
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, around: Around<'_>, stage: &mut Stage) -> Option<BeastRequest> {
        self.obey(around, stage);
        let request = self.follow_question(stage);
        if std::mem::replace(&mut self.purse, around.purse) != around.purse {
            self.is_stale = true;
            self.slots.forget();
        }
        if std::mem::take(&mut self.is_stale) {
            self.settle();
            stage.change(&format!("{DATA}.charms"), self.shown(around));
        }
        self.slots.show(&self.book, around, stage);
        request
    }

    fn obey(&mut self, around: Around<'_>, stage: &mut Stage) {
        if let Some(Value::Text(kind)) = take(stage, "charm-kind") {
            self.shows_minor = kind == "minor";
            self.forget_creature(stage);
        }
        if let Some(charm) = taken(stage, "charm") {
            self.choose(charm, stage);
        }
        if let Some(charm) = taken(stage, "charm-view") {
            self.choose(charm, stage);
            stage.change(&format!("{CHOICE}.tab"), "charms".into());
        }
        if let Some(race) = taken(stage, "charm-race") {
            (self.picked, self.is_stale) = (Some(race), true);
        }
        let search = stage.text(&format!("{CHOICE}.charm-search"));
        if search != self.search {
            (self.search, self.picked, self.is_stale) = (search, None, true);
        }
        if let Some(Value::Text(what)) = take(stage, "charm-do")
            && let Some(deed) = self.deed(&what)
        {
            self.ask(deed, stage);
        }
        if let Some(deed) = self.slots.obey(&self.book, around.creature, stage) {
            self.ask(deed, stage);
        }
    }

    fn choose(&mut self, charm: u16, stage: &mut Stage) {
        let Some(kind) = u8::try_from(charm).ok().and_then(charm_kinds::kind) else { return };
        self.shows_minor = !kind.is_major;
        if let Some(chosen) = self.chosen.get_mut(usize::from(self.shows_minor)) {
            *chosen = u8::try_from(charm).ok();
        }
        self.forget_creature(stage);
    }

    fn forget_creature(&mut self, stage: &mut Stage) {
        self.search.clear();
        stage.change(&format!("{CHOICE}.charm-search"), "".into());
        (self.picked, self.is_stale) = (None, true);
    }

    fn selected(&self) -> Option<(Charm, &'static CharmKind)> {
        let number = self.chosen.get(usize::from(self.shows_minor)).copied().flatten()?;
        let found = of_kind(&self.book, !self.shows_minor).find(|(charm, _)| charm.number == number);
        found.map(|(charm, kind)| (*charm, kind))
    }

    /// The unlocked ones come first, the best of them before the others.
    // ASSUMED(15.40): this order, which the server does not tell.
    fn sorted(&self) -> Vec<(&Charm, &'static CharmKind)> {
        let mut all: Vec<_> = of_kind(&self.book, !self.shows_minor).collect();
        all.sort_by_key(|(charm, kind)| (std::cmp::Reverse(charm.tier), kind.name));
        all
    }

    /// Something is always chosen, and only a creature that can have the charm stays marked.
    fn settle(&mut self) {
        if self.selected().is_none() {
            let first = self.sorted().first().map(|(charm, _)| charm.number);
            if let Some(chosen) = self.chosen.get_mut(usize::from(self.shows_minor)) {
                *chosen = first;
            }
        }
        let can_pick = self.selected().is_some_and(|(charm, _)| charm.tier > 0 && charm.used.is_none());
        let is_major = !self.shows_minor;
        let is_there = |race| self.book.targets.iter().any(|target| target.race == race && takes(target, is_major));
        self.picked = self.picked.filter(|race| can_pick && is_there(*race));
    }

    fn deed(&self, what: &str) -> Option<Deed> {
        if what == "reset" {
            return Some(Deed::Reset);
        }
        let (charm, _) = self.selected()?;
        match what {
            "improve" => Some(Deed::Improve(charm)),
            "clear" => Some(Deed::Clear(charm)),
            _ => Some(Deed::Assign { charm, race: self.picked? }),
        }
    }

    fn ask(&mut self, deed: Deed, stage: &mut Stage) {
        let (about, charm, price) = match deed {
            Deed::Improve(charm) => {
                let cost = charm_kinds::kind(charm.number).and_then(|kind| kind.cost(charm.tier));
                let Some(cost) = cost else { return };
                (if charm.tier == 0 { "unlock" } else { "upgrade" }, Some(charm), cost.into())
            }
            Deed::Assign { charm, .. } => ("assign", Some(charm), 0),
            Deed::Clear(charm) => {
                let Some((_, price)) = charm.used else { return };
                ("clear", Some(charm), u64::from(price))
            }
            Deed::Reset => ("reset", None, self.book.reset_price),
        };
        let kind = charm.and_then(|charm| charm_kinds::kind(charm.number));
        let question = Value::map([
            ("about", about.into()),
            ("name", kind.map_or(Value::Nil, |kind| kind.name.into())),
            ("coin", if kind.is_some_and(|kind| kind.is_major) { "points" } else { "echoes" }.into()),
            ("price", Value::Number(price as f64)),
        ]);
        self.question = Some(deed);
        stage.change(QUESTION, question);
        stage.open_window(QUESTION);
    }

    fn follow_question(&mut self, stage: &mut Stage) -> Option<BeastRequest> {
        let is_agreed = take(stage, "charm-agreed").is_some();
        self.question?;
        if !stage.interface.is_open(QUESTION) {
            self.question = None;
            return None;
        }
        if !is_agreed {
            return None;
        }
        stage.close(QUESTION);
        Some(match self.question.take()? {
            Deed::Improve(charm) => BeastRequest::ImproveCharm(charm.number),
            Deed::Assign { charm, race } => BeastRequest::AssignCharm { charm: charm.number, race },
            Deed::Clear(charm) => BeastRequest::RemoveCharm(charm.number),
            Deed::Reset => BeastRequest::ResetCharms,
        })
    }

    fn shown(&self, around: Around<'_>) -> Value {
        let chosen = self.selected();
        let is_chosen = |charm: &Charm| chosen.is_some_and(|(chosen, _)| chosen.number == charm.number);
        let cards = self.sorted().into_iter().map(|(charm, kind)| {
            let is_chosen = is_chosen(charm);
            let picked = self.picked.filter(|_| is_chosen);
            let race = charm.used.map(|(race, _)| race).or(picked);
            let look = race.map_or(Value::Nil, |race| bestiary::look(around.races.find(race), false));
            let more = [("look", look), ("is-picked", picked.is_some().into()), ("is-chosen", is_chosen.into())];
            Value::map(face(charm, kind).into_iter().chain(more))
        });
        let has_charms = self.book.charms.iter().any(|charm| charm.tier > 0);
        let is_short = around.purse.gold < self.book.reset_price;
        Value::map([
            ("kind", if self.shows_minor { "minor" } else { "major" }.into()),
            ("cards", Value::List(cards.collect())),
            ("chosen", chosen.map_or(Value::Nil, |(charm, kind)| self.chosen_shown(&charm, kind, around))),
            ("has-limit", self.book.free.is_some().into()),
            ("free", number(self.book.free.unwrap_or_default().into())),
            ("has-premium", around.has_premium.into()),
            ("reset-price", Value::Number(self.book.reset_price as f64)),
            ("is-short", is_short.into()),
            ("why-not-reset", why(&[(!has_charms, "no-charms"), (is_short, "no-gold-to-reset")])),
        ])
    }

    fn chosen_shown(&self, charm: &Charm, kind: &CharmKind, around: Around<'_>) -> Value {
        let cost = kind.cost(charm.tier);
        let has = if kind.is_major { around.purse.points } else { around.purse.echoes };
        let is_short = cost.is_some_and(|cost| has < cost.into());
        let price = charm.used.map_or(0, |(_, price)| price);
        let is_short_of_gold = around.purse.gold < price.into();
        let can_pick = charm.tier > 0 && charm.used.is_none();
        let race = charm.used.map(|(race, _)| race).or(self.picked);
        let short = if kind.is_major { "no-points" } else { "no-echoes" };
        let more = [
            ("cost", cost.unwrap_or_default().into()),
            ("coin", if kind.is_major { "charm-points" } else { "charm-echoes" }.into()),
            ("is-short", is_short.into()),
            ("next-percent", if cost.is_some() { Value::Number(kind.percent(charm.tier + 1)) } else { Value::Nil }),
            ("price", price.into()),
            ("is-short-of-gold", is_short_of_gold.into()),
            ("can-pick", can_pick.into()),
            ("creatures", self.creatures(charm, kind.is_major, around.races)),
            ("look", race.map_or(Value::Nil, |race| bestiary::look(around.races.find(race), false))),
            ("why-not-improve", why(&[(cost.is_none(), "complete"), (is_short, short)])),
            ("why-not-clear", why(&[(charm.used.is_none(), "not-used"), (is_short_of_gold, "no-gold")])),
            (
                "why-not-assign",
                why(&[
                    (charm.used.is_some(), "used"),
                    (charm.tier == 0, "locked"),
                    (self.book.free == Some(0), "none-left"),
                    (self.picked.is_none(), "no-creature"),
                ]),
            ),
        ];
        Value::map(face(charm, kind).into_iter().chain(more))
    }

    /// The ones that it can be for, or only the one that has it.
    fn creatures(&self, charm: &Charm, is_major: bool, races: &Races) -> Value {
        let row = |race: u16| (races.find(race).map_or_else(|| format!("#{race}"), |race| race.name.to_string()), race);
        let mut rows: Vec<_> = if let Some((race, _)) = charm.used {
            vec![row(race)]
        } else if charm.tier > 0 {
            let part = self.search.trim().to_lowercase();
            let targets = self.book.targets.iter().filter(|target| takes(target, is_major));
            let rows = targets.map(|target| row(target.race));
            rows.filter(|(name, _)| name.to_lowercase().contains(&part)).collect()
        } else {
            Vec::new()
        };
        rows.sort();
        let rows = rows.into_iter().map(|(name, race)| {
            Value::map([
                ("number", number(race)),
                ("name", name.into()),
                ("is-picked", (self.picked == Some(race)).into()),
            ])
        });
        Value::List(rows.collect())
    }
}
