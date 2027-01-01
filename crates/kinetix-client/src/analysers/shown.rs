// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the numbers of the analysers reach the windows.

use std::collections::BTreeMap;

use kinetix_assets::Appearances;
use kinetix_protocol::{Hunter, PartyHunt};
use kinetix_state::State;
use kinetix_ui::Value;

use super::choices::{is_on, span, target};
use super::figures::{Top, gauge, graph};
use super::gains::Summary;
use super::growth::{of_level, seconds_until};
use super::hits::{Hits, Span};
use super::hunt::length;
use super::{Analysers, DATA};
use crate::character::ELEMENTS;
use crate::party;
use crate::stage::Stage;

/// Milliseconds between two times that something is shown, as in the official client.
const FAST: u64 = 401;
const SLOW: u64 = 1000;
/// The lines of what is hit now, and of a whole session.
const SHORT_LINE: u64 = 4000;
const LONG_LINE: u64 = 30_000;
/// Horizontal lines of the graphs: of what comes for an hour, and of what comes for a second.
const ROWS: usize = 3;
const MORE_ROWS: usize = 4;
const HOUR: f64 = 60.0;
const SHORT: f64 = 4.0;
/// From this one, a number does not fit in the slot.
const LONG_COUNT: u64 = 10_000;

/// When each thing is shown again, and how high its graph is.
#[derive(Default)]
pub struct Timetable {
    fast: u64,
    slow: u64,
    lines: u64,
    tops: BTreeMap<&'static str, Top>,
}

impl Timetable {
    /// What does not come often is shown again now.
    pub fn soon(&mut self) {
        self.slow = 0;
    }

    pub fn everything(&mut self) {
        (self.fast, self.slow, self.lines) = (0, 0, 0);
    }

    pub fn is_early(&self, now: u64) -> bool {
        now < self.slow
    }

    pub fn next(&self) -> u64 {
        self.fast.min(self.slow)
    }
}

pub fn leads(state: &State) -> bool {
    own(state).is_some_and(party::leads)
}

pub fn is_in_party(state: &State) -> bool {
    own(state).is_some_and(|own| own.is_in_party())
}

fn own(state: &State) -> Option<&kinetix_state::Creature> {
    state.creatures().get(state.greeting()?.player)
}

/// The buttons of the selector, in the order of the official client, with the ones of its windows that are ready.
const WINDOWS: [(&str, &str, &str); 8] = [
    ("hunt", "hunt-analyser", "blue"),
    ("loot", "loot-analyser", ""),
    ("supplies", "supply-analyser", ""),
    ("impact", "impact-analyser", ""),
    ("received", "input-analyser", ""),
    ("experience", "xp-analyser", ""),
    ("party", "party-hunt", ""),
    ("bosses", "boss-cooldowns", ""),
];

/// Which windows are open. A window can be closed without the selector.
pub fn show_buttons(stage: &mut Stage) {
    let button = |(name, window, color): (&str, &str, &str)| {
        Value::map([
            ("name", name.into()),
            ("window", window.into()),
            ("color", color.into()),
            ("is-open", stage.interface.is_open(window).into()),
        ])
    };
    let buttons = Value::List(WINDOWS.into_iter().map(button).collect());
    stage.change(&format!("{DATA}.buttons"), buttons);
}

impl Analysers {
    pub(super) fn show(&mut self, now: u64, state: &State, files: &Appearances, stage: &mut Stage) {
        if now >= self.timetable.fast {
            self.timetable.fast = now + FAST;
            self.show_hits(now, stage);
        }
        if now >= self.timetable.slow {
            self.timetable.slow = now + SLOW;
            self.show_hunt(now, files, stage);
            self.show_gains(now, files, stage);
            self.show_experience(now, state, stage);
            self.show_party(state, stage);
        }
    }

    fn show_hits(&mut self, now: u64, stage: &mut Stage) {
        self.damage.reach(now);
        self.healing.reach(now);
        self.received.reach(now / 1000);
        let (impact, received) = (span(stage, "impact.session"), span(stage, "received.session"));
        let is_due = now >= self.timetable.lines;
        if is_due {
            let is_long = impact == Span::Session && received == Span::Session;
            self.timetable.lines = now + if is_long { LONG_LINE } else { SHORT_LINE };
        }
        for (name, hits, record) in
            [("damage", &self.damage, self.records.damage), ("healing", &self.healing, self.records.healing)]
        {
            let has_gauge = is_on(stage, &format!("impact.{name}-gauge"));
            let gauge = has_gauge.then(|| {
                let target = target(stage, &format!("impact.{name}-target"));
                gauge(whole(hits.for_a_second(impact, now)), target)
            });
            stage.change(&format!("{DATA}.{name}"), hit(hits, impact, now, record, gauge));
        }
        let kinds = self.received.kinds(received);
        let total: u64 = kinds.values().sum();
        let sources = self.received.sources(received).into_iter().map(|source| {
            let name = match source.name.as_str() {
                "" => stage.interface.translate("analysers.received.other", &[]),
                name => name.to_owned(),
            };
            Value::map([
                ("name", name.into()),
                ("amount", (source.total as f64).into()),
                ("percent", percent(source.total, total).into()),
                ("kinds", elements(&source.kinds)),
            ])
        });
        let value = Value::map([
            ("total", (total as f64).into()),
            ("most", (self.received.most as f64).into()),
            ("kinds", elements(&kinds)),
            ("sources", filled(sources.collect())),
        ]);
        stage.change(&format!("{DATA}.received"), value);

        let minutes = |span| if span == Span::Session { HOUR } else { SHORT };
        let lines: [(_, _, _, &dyn Fn() -> Vec<f64>, _); 3] = [
            ("damage", "impact-analyser", "impact.damage-graph", &|| self.damage.line(impact), impact),
            ("healing", "impact-analyser", "impact.healing-graph", &|| self.healing.line(impact), impact),
            ("received", "input-analyser", "received.graph", &|| self.received.line(received), received),
        ];
        for (name, window, choice, line, span) in lines {
            let top = self.timetable.tops.entry(name).or_default();
            let drawn = Drawn { name, window, choice, minutes: minutes(span), rows: MORE_ROWS, is_due };
            drawn.show(line, top, stage);
        }
    }

    fn show_hunt(&mut self, now: u64, files: &Appearances, stage: &mut Stage) {
        self.hunt.reach(now);
        let totals = self.hunt.totals(&self.prices, files);
        let named = |list: &BTreeMap<String, u64>| {
            let row = |(name, count): (&String, &u64)| {
                Value::map([("name", name.as_str().into()), ("count", (*count as f64).into())])
            };
            filled(list.iter().map(row).collect())
        };
        let value = Value::map([
            ("time", length(self.hunt.seconds(now)).into()),
            ("raw", (totals.raw_experience as f64).into()),
            ("gained", (totals.experience as f64).into()),
            ("raw-for-an-hour", whole(totals.raw_for_an_hour).into()),
            ("for-an-hour", whole(totals.for_an_hour).into()),
            ("loot", (totals.loot as f64).into()),
            ("supplies", (totals.supplies as f64).into()),
            ("balance", (totals.balance() as f64).into()),
            ("sign", sign(totals.balance())),
            ("damage", (totals.damage as f64).into()),
            ("damage-for-an-hour", whole(self.hunt.for_an_hour(totals.damage, now)).into()),
            ("healing", (totals.healing as f64).into()),
            ("healing-for-an-hour", whole(self.hunt.for_an_hour(totals.healing, now)).into()),
            ("killed", named(&self.hunt.killed)),
            ("looted", named(&self.hunt.looted)),
        ]);
        stage.change(&format!("{DATA}.hunt"), value);
    }

    fn show_gains(&mut self, now: u64, files: &Appearances, stage: &mut Stage) {
        let second = now / 1000;
        let prices = &self.prices;
        let loot = |item: u16| prices.of_loot(item, files);
        let supply = |item: u16| prices.of_supply(item, files);
        let both: [(_, _, _, &dyn Fn(u16) -> u64); 2] = [
            ("loot", "loot-analyser", self.loot.summary(second, loot), &loot),
            ("supplies", "supply-analyser", self.supplies.summary(second, supply), &supply),
        ];
        for (name, window, summary, price) in both {
            let for_an_hour = whole(summary.for_an_hour);
            let has_gauge = is_on(stage, &format!("{name}.gauge"));
            let gauge = has_gauge.then(|| gauge(for_an_hour, target(stage, &format!("{name}.target"))));
            let value = Value::map([
                ("total", (summary.total as f64).into()),
                ("for-an-hour", for_an_hour.into()),
                ("items", things(&summary, price, files)),
                ("gauge", gauge.unwrap_or_default()),
            ]);
            stage.change(&format!("{DATA}.{name}"), value);
            let choice = format!("{name}.graph");
            let drawn = Drawn { name, window, choice: &choice, minutes: HOUR, rows: ROWS, is_due: true };
            drawn.show(&|| summary.line.clone(), self.timetable.tops.entry(name).or_default(), stage);
        }
    }

    fn show_experience(&mut self, now: u64, state: &State, stage: &mut Stage) {
        self.raw.reach(now / 1000);
        self.gained.reach(now / 1000);
        let player = state.player();
        let for_an_hour = self.gained.for_an_hour();
        let missing = of_level(player.level.saturating_add(1)).saturating_sub(player.experience);
        // ASSUMED(15.40): written as the length of a hunt.
        let until = seconds_until(missing, for_an_hour).map(|seconds| length(seconds.saturating_add(59)));
        let target = target(stage, "experience.target");
        let gauge = is_on(stage, "experience.gauge").then(|| gauge(whole(for_an_hour), target));
        let progress = f64::from(player.progress.min(10_000)) / 100.0;
        let value = Value::map([
            ("raw", (self.raw.total as f64).into()),
            ("gained", (self.gained.total as f64).into()),
            ("raw-for-an-hour", whole(self.raw.for_an_hour()).into()),
            ("for-an-hour", whole(for_an_hour).into()),
            ("missing", (missing as f64).into()),
            ("next-level", until.map_or(Value::Nil, Value::from)),
            ("progress", progress.into()),
            ("to-go", whole(100.0 - progress).into()),
            ("target", target.into()),
            ("gauge", gauge.unwrap_or_default()),
        ]);
        stage.change(&format!("{DATA}.experience"), value);
        let (window, choice) = ("xp-analyser", "experience.graph");
        let drawn = Drawn { name: "experience", window, choice, minutes: HOUR, rows: ROWS, is_due: true };
        drawn.show(&|| self.gained.line(), self.timetable.tops.entry("experience").or_default(), stage);
    }

    fn show_party(&self, state: &State, stage: &mut Stage) {
        let nobody = PartyHunt::default();
        let party = self.party.as_ref().unwrap_or(&nobody);
        let sum =
            |of: fn(&Hunter) -> u64| party.hunters.iter().fold(0_u64, |sum, hunter| sum.saturating_add(of(hunter)));
        let (loot, supplies) = (sum(|hunter| hunter.loot), sum(|hunter| hunter.supplies));
        let hunters = party.hunters.iter().map(|hunter| {
            let balance = difference(hunter.loot, hunter.supplies);
            let class = match hunter {
                _ if hunter.number == party.leader => "leader",
                _ if !hunter.is_in_party && hunter.number != 0 => "gone",
                _ => "member",
            };
            let name = match hunter.number {
                0 => stage.interface.translate("analysers.party.others", &[]),
                _ => hunter.name.clone(),
            };
            Value::map([
                ("name", name.into()),
                ("class", class.into()),
                ("leads", (hunter.number == party.leader).into()),
                ("are-others", (hunter.number == 0).into()),
                ("loot", (hunter.loot as f64).into()),
                ("supplies", (hunter.supplies as f64).into()),
                ("balance", (balance as f64).into()),
                ("sign", sign(balance)),
                ("damage", (hunter.damage as f64).into()),
                ("healing", (hunter.healing as f64).into()),
            ])
        });
        let balance = difference(loot, supplies);
        let value = Value::map([
            ("time", length(party.seconds.into()).into()),
            ("is-current", is_in_party(state).into()),
            ("is-leader", leads(state).into()),
            ("by-leader", party.is_by_leader.into()),
            ("loot", (loot as f64).into()),
            ("supplies", (supplies as f64).into()),
            ("balance", (balance as f64).into()),
            ("sign", sign(balance)),
            ("hunters", Value::List(hunters.collect())),
        ]);
        stage.change(&format!("{DATA}.party"), value);
    }
}

/// A graph, which is only made while someone sees it.
struct Drawn<'a> {
    name: &'a str,
    window: &'a str,
    choice: &'a str,
    minutes: f64,
    rows: usize,
    is_due: bool,
}

impl Drawn<'_> {
    fn show(&self, line: &dyn Fn() -> Vec<f64>, top: &mut Top, stage: &mut Stage) {
        let path = format!("{DATA}.graphs.{}", self.name);
        if !is_on(stage, self.choice) || !stage.interface.is_open(self.window) {
            stage.change(&path, Value::Nil);
        } else if self.is_due || stage.value(&path) == Value::Nil {
            stage.change(&path, graph(&line(), top, self.minutes, self.rows));
        }
    }
}

fn hit(hits: &Hits, span: Span, now: u64, record: u32, gauge: Option<Value>) -> Value {
    Value::map([
        ("total", (hits.total(span) as f64).into()),
        ("for-a-second", whole(hits.for_a_second(span, now)).into()),
        ("most", whole(hits.most(span)).into()),
        ("record", record.into()),
        ("kinds", elements(hits.kinds(span))),
        ("gauge", gauge.unwrap_or_default()),
    ])
}

/// The kinds of a damage, from the greatest.
fn elements(kinds: &BTreeMap<u8, u64>) -> Value {
    let total: u64 = kinds.values().sum();
    let mut kinds: Vec<_> = kinds.iter().collect();
    kinds.sort_by_key(|(_, amount)| std::cmp::Reverse(**amount));
    let known = kinds.into_iter().filter_map(|(kind, amount)| Some((ELEMENTS.get(usize::from(*kind))?, amount)));
    let shown = known.map(|(name, amount)| {
        Value::map([
            ("element", (*name).into()),
            ("amount", (*amount as f64).into()),
            ("percent", percent(*amount, total).into()),
        ])
    });
    filled(shown.collect())
}

/// A window has something else to show when there is nothing in a list.
fn filled(list: Vec<Value>) -> Value {
    if list.is_empty() { Value::Nil } else { Value::List(list) }
}

fn things(summary: &Summary, price: &dyn Fn(u16) -> u64, files: &Appearances) -> Value {
    let shown = summary.items.iter().map(|(item, count)| {
        let price = price(*item);
        let short = if *count < LONG_COUNT { count.to_string() } else { format!("{}k", count / 1000) };
        let slot = Value::map([
            ("id", u32::from(*item).into()),
            ("amount", ((*count).min(100) as f64).into()),
            ("count", short.into()),
        ]);
        Value::map([
            ("slot", slot),
            ("name", files.name(*item).into()),
            ("price", (price as f64).into()),
            ("sum", (price.saturating_mul(*count) as f64).into()),
        ])
    });
    Value::List(shown.collect())
}

fn whole(number: f64) -> f64 {
    number.round()
}

/// Of a hundred, with one digit after the point.
// ASSUMED(15.40): the digits.
fn percent(part: u64, whole: u64) -> String {
    format!("{:.1}", part as f64 * 100.0 / whole.max(1) as f64)
}

fn sign(balance: i64) -> Value {
    if balance < 0 { "loss".into() } else { "gain".into() }
}

fn difference(loot: u64, supplies: u64) -> i64 {
    i64::try_from(i128::from(loot) - i128::from(supplies)).unwrap_or(if loot < supplies { i64::MIN } else { i64::MAX })
}
