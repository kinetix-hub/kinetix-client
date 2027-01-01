// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window of the shrine shows.

use kinetix_assets::Appearances;
use kinetix_protocol::{Imbuement, OnShrine};
use kinetix_ui::{Interface, Value};

use super::Means;
use super::bench::Bench;
use crate::clock;
use crate::inspect;

/// What is imbued when it is not a thing of the player.
const BLANK_SCROLL: u16 = 51_442;
const STRENGTHS: [&str; 3] = ["basic", "intricate", "powerful"];

pub fn strength_of(name: &Value) -> Option<u8> {
    (0..).zip(STRENGTHS).find_map(|(strength, known)| (*name == Value::from(known)).then_some(strength))
}

/// What is explained while the pointer is over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Ingredient(usize),
    Time,
    Imbue,
    Clear,
}

/// Every word begins with a large letter, as in the official client.
fn titled(name: &str) -> String {
    let word = |word: &str| {
        let mut letters = word.chars();
        letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect::<String>()
    };
    name.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

fn thing(id: u16, tier: u8) -> Value {
    Value::map([
        ("id", u32::from(id).into()),
        ("amount", 1.into()),
        ("tier", if tier > 0 { u32::from(tier).into() } else { Value::Nil }),
        ("large-tier", u32::from(tier.saturating_sub(1)).into()),
    ])
}

fn listed(imbuement: &Imbuement, bench: &Bench) -> Value {
    Value::map([
        ("number", imbuement.number.into()),
        ("picture", inspect::imbuement(imbuement.icon)),
        ("chosen", (bench.number == Some(imbuement.number)).into()),
    ])
}

fn ingredients(imbuement: &Imbuement, bench: &Bench) -> Value {
    let row = |(place, part): (u32, &kinetix_protocol::Ingredient)| {
        let owned = bench.owned(part.id);
        let look = [("id", u32::from(part.id).into()), ("amount", u32::from(part.amount.min(u8::MAX.into())).into())];
        Value::map([
            ("place", place.into()),
            ("look", Value::map(look)),
            ("owned", u32::from(owned).into()),
            ("needed", u32::from(part.amount).into()),
            ("short", (owned < part.amount).into()),
        ])
    };
    Value::List((0..).zip(&imbuement.ingredients).map(row).collect())
}

pub fn window(bench: &Bench, means: &Means, files: &Appearances, interface: &Interface) -> Value {
    let text = |key: &str, name: &str| interface.translate(&format!("imbuing.{key}"), &[("name", name.into())]);
    let (kind, id, tier, places) = match &bench.shrine.lies {
        OnShrine::Nothing => ("nothing", 0, 0, &[][..]),
        OnShrine::Thing { id, tier, places } => ("thing", *id, *tier, &places[..]),
        OnShrine::Scroll { .. } => ("scroll", BLANK_SCROLL, 0, &[][..]),
    };
    let has_places = !places.is_empty();
    let places = (0_u32..).zip(places).map(|(number, place)| {
        let picture = place.as_ref().map_or(Value::Nil, |imbued| inspect::imbuement(imbued.imbuement.icon));
        let is_chosen = number as usize == bench.place;
        Value::map([("number", number.into()), ("picture", picture), ("chosen", is_chosen.into())])
    });
    let (imbued, chosen) = (bench.imbued(), bench.chosen());
    let (price, can_act) = match (imbued, chosen) {
        (Some(imbued), _) => (imbued.removal, means.gold >= imbued.removal.into()),
        (None, Some(chosen)) => (chosen.price, bench.can_imbue(chosen, means)),
        (None, None) => (0, false),
    };
    let lasts = imbued.map_or(Value::Nil, |imbued| {
        let whole = f64::from(imbued.imbuement.seconds.max(1));
        Value::map([
            ("percent", (f64::from(imbued.left) * 100.0 / whole).min(100.0).into()),
            ("left", clock::left_minutes(imbued.left).into()),
        ])
    });
    let listing = match (bench.is_scroll(), imbued) {
        (true, _) => "scrolls",
        (false, Some(_)) => "imbued",
        (false, None) => "empty",
    };
    let acting = match (bench.is_scroll(), imbued, chosen) {
        (_, Some(imbued), _) => text("acts.clear", &imbued.imbuement.name),
        (true, None, Some(chosen)) => text("acts.scroll", &chosen.name),
        (false, None, Some(chosen)) => text("acts.imbue", &chosen.name),
        (_, None, None) => String::new(),
    };
    Value::map([
        ("kind", kind.into()),
        ("premium", means.has_premium.into()),
        ("scroll", thing(BLANK_SCROLL, 0)),
        ("name", titled(files.name(id)).into()),
        ("thing", if id == 0 { Value::Nil } else { thing(id, tier) }),
        ("has-places", has_places.into()),
        ("places", Value::List(places.collect())),
        ("listing", listing.into()),
        ("strength", STRENGTHS.get(usize::from(bench.strength)).copied().unwrap_or_default().into()),
        ("offers", Value::List(bench.listed().into_iter().map(|offer| listed(offer, bench)).collect())),
        ("about", chosen.map_or(Value::Nil, |chosen| chosen.about.as_str().into())),
        ("acting", acting.into()),
        ("has-chosen", chosen.is_some().into()),
        ("ingredients", chosen.map_or(Value::Nil, |chosen| ingredients(chosen, bench))),
        ("lasts", lasts),
        ("price", price.into()),
        ("short", (means.gold < price.into()).into()),
        ("can-act", can_act.into()),
        ("gold", Value::Number(means.gold as f64)),
    ])
}

pub fn pointed(bench: &Bench, interface: &Interface) -> Option<Part> {
    let over = |part: &str| interface.is_pointed(&format!("#imbuing .{part}"));
    let chosen = bench.chosen()?;
    if bench.imbued().is_some() {
        return [("imbuing-time", Part::Time), ("imbuing-act", Part::Clear)]
            .into_iter()
            .find_map(|(name, part)| over(name).then_some(part));
    }
    let ingredient = (0..chosen.ingredients.len()).find(|place| over(&format!("ingredient-{place}")));
    ingredient.map(Part::Ingredient).or_else(|| over("imbuing-act").then_some(Part::Imbue))
}

pub fn words(part: Part, bench: &Bench, interface: &Interface) -> String {
    let (key, name) = match part {
        Part::Ingredient(place) => {
            let Some(part) = bench.chosen().and_then(|chosen| chosen.ingredients.get(place)) else {
                return String::new();
            };
            (if bench.owned(part.id) < part.amount { "short-of" } else { "takes" }, part.name.as_str())
        }
        Part::Time => ("time", ""),
        Part::Imbue => ("imbue", ""),
        Part::Clear => ("clear", ""),
    };
    interface.translate(&format!("imbuing.about.{key}"), &[("name", name.into())])
}
