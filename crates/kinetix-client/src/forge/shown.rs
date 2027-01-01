// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the pages of the forge show.

use kinetix_assets::Appearances;
use kinetix_protocol::{ForgePast, ForgeThing};
use kinetix_ui::{Interface, Value};

use super::bench::{self, Bench, LESS_LOSS, LOSS, LUCK, MORE_LUCK, Means, Tiered};
use crate::clock;

/// What the works take, as things.
const DUST: u16 = 37_160;
const SLIVER: u16 = 37_109;
const CORE: u16 = 37_110;
/// The works, by their number.
const WORKS: [&str; 5] = ["fusion", "transfer", "conversion", "converged-fusion", "converged-transfer"];

pub fn thing((id, tier): Tiered) -> Value {
    Value::map([
        ("id", u32::from(id).into()),
        ("amount", 1.into()),
        ("tier", if tier > 0 { u32::from(tier).into() } else { Value::Nil }),
        ("large-tier", u32::from(tier.saturating_sub(1)).into()),
    ])
}

/// The same when only its shape is seen.
fn shape(thing: Value) -> Value {
    with(thing, "is-shadow", true.into())
}

pub fn with(thing: Value, name: &str, value: Value) -> Value {
    let Value::Map(mut map) = thing else { return thing };
    map.insert(name.to_owned(), value);
    Value::Map(map)
}

fn big(number: u64) -> Value {
    Value::Number(number as f64)
}

/// Things to choose from, with how many there are of each.
fn grid(things: &[ForgeThing], chosen: Option<Tiered>) -> Value {
    let cell = |(number, own): (u32, &ForgeThing)| {
        let count = if own.amount > 1 { own.amount.to_string().into() } else { Value::Nil };
        Value::map([
            ("number", number.into()),
            ("look", with(thing((own.id, own.tier)), "count", count)),
            ("chosen", (chosen == Some((own.id, own.tier))).into()),
        ])
    };
    Value::List((0..).zip(things).map(cell).collect())
}

/// How many there are of the one that is used up.
fn counted(amount: u16) -> [(&'static str, Value); 2] {
    [("count", format!("{amount}/1").into()), ("none", (amount == 0).into())]
}

/// An amount that is not known yet counts as not enough.
fn priced(price: u64, owned: u64) -> Value {
    let amount = if price > 0 { big(price) } else { Value::Nil };
    Value::map([("amount", amount), ("short", (price == 0 || owned < price).into())])
}

pub fn fusion(bench: &Bench, means: &Means, files: &Appearances) -> Value {
    let (chosen, cost) = (bench.fusion, bench.fusion_cost(files));
    let seconds = bench.seconds();
    let tier = chosen.first.map_or(0, |(_, tier)| tier);
    let second = chosen.second.map(|id| (id, tier));
    let risen = chosen.first.map(|(id, tier)| thing((id, tier.saturating_add(1))));
    let amount = seconds.iter().find(|own| Some(own.id) == chosen.second).map_or(0, |own| own.amount);
    let is_here = bench.stock.is_some();
    let rate = |is_better: bool, usual: u32, better: u32| (if is_better { better } else { usual }).into();
    let shown = [
        ("converges", chosen.converges.into()),
        ("firsts", grid(&bench.firsts(), chosen.first)),
        ("first", chosen.first.map_or(Value::Nil, thing)),
        ("result", risen.clone().map_or(Value::Nil, shape)),
        ("risen", risen.unwrap_or_default()),
        ("has-many", (seconds.len() > 1).into()),
        ("seconds", grid(&seconds, second)),
        ("second", second.map_or(Value::Nil, thing)),
        ("dust", priced(cost.dust, means.dust)),
        ("dust-thing", thing((DUST, 0))),
        ("luck", rate(chosen.for_luck, LUCK, MORE_LUCK)),
        ("more-luck", MORE_LUCK.into()),
        ("for-luck", chosen.for_luck.into()),
        ("can-have-luck", (is_here && bench.can_have_luck(means)).into()),
        ("no-core-for-luck", (!bench.can_have_luck(means)).into()),
        ("loss", rate(chosen.for_safety, LOSS, LESS_LOSS)),
        ("less-loss", LESS_LOSS.into()),
        ("for-safety", chosen.for_safety.into()),
        ("can-have-safety", (is_here && bench.can_have_safety(means)).into()),
        ("no-core-for-safety", (!bench.can_have_safety(means)).into()),
        ("gold", priced(cost.gold, means.gold)),
        ("can-act", bench.can_fuse(means, files).into()),
    ];
    Value::map(shown.into_iter().chain(counted(amount)))
}

pub fn transfer(bench: &Bench, means: &Means, files: &Appearances) -> Value {
    let (chosen, cost) = (bench.transfer, bench.transfer_cost(files));
    let givers = bench.givers();
    let amount = givers.iter().find(|own| Some((own.id, own.tier)) == chosen.from).map_or(0, |own| own.amount);
    let shown = [
        ("converges", chosen.converges.into()),
        ("givers", grid(&givers, chosen.from)),
        ("takers", grid(&bench.takers(), chosen.to.map(|to| (to, 0)))),
        ("from", chosen.from.map_or(Value::Nil, thing)),
        ("to", chosen.to.map_or(Value::Nil, |to| thing((to, bench.given_tier())))),
        ("dust", priced(cost.dust, means.dust)),
        ("dust-thing", thing((DUST, 0))),
        ("cores", priced(cost.cores, means.cores)),
        ("core-thing", thing((CORE, 0))),
        ("gold", priced(cost.gold, means.gold)),
        ("can-act", bench.can_transfer(means, files).into()),
    ];
    Value::map(shown.into_iter().chain(counted(amount)))
}

pub fn conversion(bench: &Bench, means: &Means) -> Value {
    let panel = |from: u16, to: u16, price: u64, owned: u64| {
        let (from, to) = (thing((from, 0)), thing((to, 0)));
        let can_pay = price > 0 && owned >= price;
        Value::map([
            ("from", from),
            ("to", to),
            ("price", big(price)),
            ("short", (owned < price).into()),
            ("can", can_pay.into()),
        ])
    };
    let level = bench.prices.level;
    let limit = bench.limit_cost();
    Value::map([
        ("slivers", panel(DUST, SLIVER, bench::SLIVERS_DUST, means.dust)),
        ("core", panel(SLIVER, CORE, bench::CORE_SLIVERS, means.slivers)),
        ("limit", panel(DUST, DUST, limit.unwrap_or_default(), means.dust)),
        ("can-rise", limit.is_some().into()),
        ("made", bench::SLIVERS.into()),
        ("now", big(bench::limit(level))),
        ("next", big(bench::limit(level.saturating_add(1)))),
    ])
}

/// The server writes what was done as a page of the web.
fn plain(text: &str, interface: &Interface) -> String {
    let (mut lines, mut rest) = (vec![String::new()], text);
    while let Some((before, after)) = rest.split_once('<') {
        let (mark, after) = after.split_once('>').unwrap_or((after, ""));
        if let Some(line) = lines.last_mut() {
            line.push_str(before);
        }
        match mark {
            "br" | "br/" | "/li" | "/ul" => lines.push(String::new()),
            "li" => lines.push("• ".into()),
            _ => {}
        }
        rest = after;
    }
    if let Some(line) = lines.last_mut() {
        line.push_str(rest);
    }
    let line = |line: &str| match line.trim().strip_prefix("• ") {
        Some(part) => format!("• {}", interface.server_text(part)),
        None => interface.server_text(line.trim()),
    };
    let lines = lines.iter().filter(|line| !line.trim().is_empty());
    lines.map(|text| line(text)).collect::<Vec<_>>().join("\n")
}

pub fn past(past: &ForgePast, interface: &Interface) -> Value {
    let mut deeds: Vec<_> = past.deeds.iter().collect();
    deeds.sort_by_key(|deed| std::cmp::Reverse(deed.at));
    let row = |deed: &&kinetix_protocol::ForgeDeed| {
        let work = WORKS.get(usize::from(deed.kind)).copied().unwrap_or_default();
        Value::map([
            ("at", clock::moment(deed.at.into()).into()),
            ("work", work.into()),
            ("text", plain(&deed.text, interface).into()),
        ])
    };
    Value::map([
        ("rows", Value::List(deeds.iter().map(row).collect())),
        ("page", (u32::from(past.page) + 1).into()),
        ("pages", u32::from(past.pages.max(1)).into()),
        ("has-before", (past.page > 0).into()),
        ("has-more", (u32::from(past.page) + 1 < u32::from(past.pages)).into()),
    ])
}
