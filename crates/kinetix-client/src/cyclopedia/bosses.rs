// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The page with every boss: how many of each one were killed, and which of them stay in sight at the side.

use kinetix_assets::Races;
use kinetix_protocol::{BeastKills, BeastRequest, BossLine, BossRank, BossSteps};
use kinetix_ui::Value;

use super::tracker::Tracker;
use super::{CHOICE, DATA, beast_page, bestiary, number, put, take, taken};
use crate::stage::Stage;

/// Two lines of four.
const ON_A_PAGE: usize = 8;
/// Which bosses are shown: by the rank, and then by how well they are known.
const FILTERS: [&str; 8] = ["bane", "archfoe", "nemesis", "no-kills", "few-kills", "prowess", "expertise", "mastery"];
const RANKS: usize = 3;
const SEARCH: &str = "boss-search";

pub type Rules = [BossSteps; RANKS];

pub fn steps(rules: &Rules, rank: BossRank) -> BossSteps {
    rules.get(rank as usize).copied().unwrap_or_default()
}

/// The sign of a rank, and the boss points that it gives.
pub fn rank(rules: &Rules, rank: BossRank) -> Value {
    let [prowess, expertise, mastery] = steps(rules, rank).points.map(number);
    let name = FILTERS.get(rank as usize).copied().unwrap_or_default();
    Value::map([("name", name.into()), ("prowess", prowess), ("expertise", expertise), ("mastery", mastery)])
}

/// From 0, never killed, to 4, mastery.
fn stage(steps: BossSteps, kills: u32) -> usize {
    if kills == 0 { 0 } else { 1 + steps.kills.iter().filter(|&&step| kills >= step.into()).count() }
}

/// The bar with the kills, and the stars below it.
pub fn progress(rules: &Rules, rank: BossRank, kills: u32) -> Value {
    let steps = steps(rules, rank);
    let stage = stage(steps, kills);
    Value::map([
        ("kills", beast_page::kills(BeastKills { done: kills, steps: steps.kills }, stage > RANKS)),
        ("prowess", (stage > 1).into()),
        ("expertise", (stage > 2).into()),
        ("mastery", (stage > RANKS).into()),
    ])
}

#[derive(Default)]
pub struct Bosses {
    all: Vec<BossLine>,
    /// What is shown, and the text that is searched.
    filters: [bool; FILTERS.len()],
    search: String,
    page: usize,
    /// The boss whose page is wanted, until it is known where it is.
    wanted: Option<u16>,
    /// The bosses at the side, as they were when the page was made.
    followed: u32,
    is_stale: bool,
}

impl Bosses {
    /// Everything is shown at first.
    pub fn begin(stage: &mut Stage) {
        for name in FILTERS {
            stage.change(&format!("{CHOICE}.bosses.{name}"), true.into());
        }
        stage.change(&format!("{CHOICE}.{SEARCH}"), "".into());
    }

    pub fn hear(&mut self, all: &[BossLine]) {
        self.all = all.to_vec();
        self.is_stale = true;
    }

    pub fn refresh(&mut self) {
        self.is_stale = true;
    }

    pub fn look_at(&mut self, race: u16, stage: &mut Stage) {
        Self::begin(stage);
        (self.wanted, self.is_stale) = (Some(race), true);
    }

    /// Returns what to ask the server for.
    pub fn update(
        &mut self,
        races: &Races,
        rules: &Rules,
        tracker: &Tracker,
        stage: &mut Stage,
    ) -> Option<BeastRequest> {
        let filters = FILTERS.map(|name| stage.is_true(&format!("{CHOICE}.bosses.{name}")));
        let search = stage.text(&format!("{CHOICE}.{SEARCH}")).trim().to_lowercase();
        if (filters, &search) != (self.filters, &self.search) {
            (self.filters, self.search, self.page, self.is_stale) = (filters, search, 0, true);
        }
        if let Some(way) = take(stage, "boss-turn").and_then(|way| way.number()) {
            self.page = if way > 0.0 { self.page + 1 } else { self.page.saturating_sub(1) };
            self.is_stale = true;
        }
        let request = taken(stage, "boss-follow").and_then(|race| {
            let on = !tracker.follows(race);
            (!on || !tracker.is_full()).then_some(BeastRequest::Follow { race, on })
        });
        if std::mem::replace(&mut self.followed, tracker.changes()) != tracker.changes() {
            self.is_stale = true;
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(races, rules, tracker, stage);
        }
        request
    }

    /// The known ones come first. A boss that was never killed has no name, and is not found by it.
    // ASSUMED(15.40): this order, which the server does not tell.
    fn shown<'a>(&self, races: &'a Races, rules: &Rules) -> Vec<(BossLine, &'a str)> {
        let named = |line: &BossLine| races.find(line.race).map_or("", |race| &*race.name);
        let is_on = |place: usize| self.filters.get(place).copied().unwrap_or_default();
        let is_shown = |line: &&BossLine| {
            is_on(line.rank as usize)
                && is_on(RANKS + stage(steps(rules, line.rank), line.kills))
                && (self.search.is_empty() || line.kills > 0 && named(line).to_lowercase().contains(&self.search))
        };
        let mut shown: Vec<_> = self.all.iter().filter(is_shown).map(|line| (*line, named(line))).collect();
        shown.sort_by_key(|(line, name)| (line.kills == 0, *name, line.race));
        shown
    }

    fn show(&mut self, races: &Races, rules: &Rules, tracker: &Tracker, stage: &mut Stage) {
        let shown = self.shown(races, rules);
        let wanted = self.wanted.and_then(|race| shown.iter().position(|(line, _)| line.race == race));
        if let Some(place) = wanted {
            (self.page, self.wanted) = (place / ON_A_PAGE, None);
        }
        let last = shown.len().saturating_sub(1) / ON_A_PAGE;
        self.page = self.page.min(last);
        let card = |(line, _): &(BossLine, &str)| {
            let (race, is_known, follows) = (races.find(line.race), line.kills > 0, tracker.follows(line.race));
            Value::map([
                ("number", number(line.race)),
                ("is-known", is_known.into()),
                ("name", if is_known { bestiary::name(race, line.race) } else { "?".into() }),
                ("look", bestiary::look(race, !is_known)),
                ("rank", rank(rules, line.rank)),
                ("progress", progress(rules, line.rank, line.kills)),
                ("follows", follows.into()),
                ("is-full", (!follows && tracker.is_full()).into()),
            ])
        };
        let cards = shown.iter().skip(self.page * ON_A_PAGE).take(ON_A_PAGE).map(card).collect();
        let [bane, archfoe, nemesis] = [BossRank::Bane, BossRank::Archfoe, BossRank::Nemesis].map(|it| rank(rules, it));
        let shown = Value::map([
            ("cards", Value::List(cards)),
            ("page", (self.page as u32 + 1).into()),
            ("pages", (last as u32 + 1).into()),
            ("is-first", (self.page == 0).into()),
            ("is-last", (self.page == last).into()),
            ("ranks", Value::map([("bane", bane), ("archfoe", archfoe), ("nemesis", nemesis)])),
        ]);
        put(stage, &format!("{DATA}.bosstiary"), shown);
    }
}
