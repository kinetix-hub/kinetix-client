// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What protects the character.

use kinetix_protocol::Defence;
use kinetix_ui::Value;

use super::offence::there;
use super::stat::{of_skill, part, plain, some, source, sources, stat, times, told};
use crate::character::{ELEMENTS, percent};

/// The ones that are seen even when nothing protects from them.
const COMMON: usize = 7;

pub fn numbers(of: &Defence) -> Value {
    let [defense, equipment] = of.defense.map(plain);
    let parts = [
        source("equipment", equipment),
        of_skill(of.skill.skill, plain(of.skill.amount)),
        source("wheel", plain(of.from_wheel)),
    ];
    let [dodge, equipped, amplified, event, wheel, calendar] = of.dodge;
    let left = [
        Value::map(stat("skills.defense", defense, parts)),
        Value::map(stat("skills.armor", plain(of.armor), [])),
        some("skills.mantra", plain(of.mantra), []),
        mitigation(of),
        magic_shield(of.magic_shield),
        some(
            "skills.dodge",
            part(dodge),
            sources(
                ["equipment", "amplification", "wheel", "event", "calendar"],
                &[equipped, amplified, wheel, event, calendar],
            ),
        ),
        some("skills.reflection", plain(of.reflection), []),
    ];
    Value::map([("left", there(left)), ("right", Value::List(resistances(of)))])
}

/// The defence and the skill are added, and the rest multiplies them.
fn mitigation(of: &Defence) -> Value {
    let [all, equipment, defence, skill, wheel] = of.mitigation;
    let factor = |name: &str, by: f64| if by == 1.0 { None } else { source(name, times(by)) };
    let parts = [
        source("defence", part(defence)),
        of_skill(of.skill.skill, part(skill)),
        factor("equipment", equipment),
        factor("wheel", wheel),
    ];
    Value::map(stat("skills.mitigation", part(all), parts))
}

fn magic_shield((all, flat, share): (u32, u16, f64)) -> Value {
    let parts = [
        (flat != 0).then(|| told("strength.direct", plain(flat), [])).flatten(),
        (share != 0.0 && share != 1.0).then(|| told("strength.by-part", times(share), [])).flatten(),
    ];
    let others = [("flat", u32::from(flat).into()), ("percent", percent(share).into())];
    if all == 0 {
        return Value::Nil;
    }
    Value::map(stat("strength.magic-shield", plain(all), parts).into_iter().chain(others))
}

fn resistances(of: &Defence) -> Vec<Value> {
    let amount = |number: usize| {
        let known = of.resistances.iter().find(|one| usize::from(one.element) == number);
        known.map_or(0.0, |one| one.part)
    };
    let all = ELEMENTS.iter().enumerate().map(|(number, name)| (number, name, amount(number)));
    all.filter(|(number, _, part)| *number < COMMON || *part != 0.0)
        .map(|(_, name, amount)| {
            let (change, hint) = match amount {
                ..0.0 => ("worse", "strength.takes-more"),
                0.0 => ("same", "strength.takes-less"),
                _ => ("better", "strength.takes-less"),
            };
            let stat = stat(&format!("elements.{name}"), part(amount), []);
            let more = [
                ("change", change.into()),
                ("element", (*name).into()),
                ("hint", hint.into()),
                ("percent", percent(amount.abs()).into()),
            ];
            Value::map(stat.into_iter().filter(|(name, _)| *name != "hint").chain(more))
        })
        .collect()
}
