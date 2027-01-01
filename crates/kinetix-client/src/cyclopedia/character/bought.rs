// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character bought in the store and still has.

use kinetix_protocol::Bought;
use kinetix_ui::Value;

use crate::clock;

/// What a hireling can do, in the order of the numbers of the server.
const JOBS: [&str; 4] = ["banker", "trader", "cook", "steward"];

pub fn page(of: &Bought) -> Value {
    let named = |all: &[(String, u8)]| {
        let told = all
            .iter()
            .map(|(name, count)| Value::map([("name", name.as_str().into()), ("count", u32::from(*count).into())]));
        list(told)
    };
    let jobs = of.hireling_jobs.iter().filter_map(|job| JOBS.get(usize::from(*job)));
    let things = of.house_items.iter().map(|(item, name, count)| {
        Value::map([
            ("thing", Value::map([("id", u32::from(*item).into())])),
            ("name", name.as_str().into()),
            ("count", u32::from(*count).into()),
        ])
    });
    Value::map([
        ("store-boost", clock::hours(of.boosts.0).into()),
        ("daily-boost", clock::hours(of.boosts.1).into()),
        ("blessings", named(&of.blessings)),
        ("prey-places", u32::from(of.prey_places).into()),
        ("prey-cards", u32::from(of.prey_cards).into()),
        ("weekly-tasks", yes(of.has_weekly_tasks)),
        ("instant-rewards", u32::from(of.instant_rewards).into()),
        ("charm-expansion", yes(of.has_charm_expansion)),
        ("hirelings", u32::from(of.hirelings).into()),
        ("jobs", list(jobs.map(|job| (*job).into()))),
        ("dresses", named(&of.hireling_dresses)),
        ("house-items", list(things)),
    ])
}

fn yes(is_so: bool) -> Value {
    if is_so { "yes" } else { "no" }.into()
}

/// Nothing when it is empty, so that the page says it.
fn list(all: impl Iterator<Item = Value>) -> Value {
    let all: Vec<_> = all.collect();
    if all.is_empty() { Value::Nil } else { Value::List(all) }
}
