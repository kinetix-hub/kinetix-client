// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What makes the attacks and the spells of the character stronger.

use kinetix_protocol::{ElementParts, OfSkill, Offence};
use kinetix_ui::Value;

use super::stat::{Figure, chance, list, more, of_skill, part, plain, skill_name, some, source, sources, stat, told};
use crate::character::{element, percent};

pub fn numbers(of: &Offence) -> Value {
    let [critical_chance, chances @ ..] = of.critical_chance;
    let [damage, damages @ ..] = of.critical_damage;
    let [life, lives @ ..] = of.life_leech;
    let [mana, manas @ ..] = of.mana_leech;
    let [onslaught, onslaughts @ ..] = of.onslaught;
    let critical = ["flat-bonus", "equipment", "imbuement", "wheel", "concoction", "event"];
    let leech = ["equipment", "imbuement", "wheel", "event"];
    let with = |mut stat: Value, more: (&str, Value)| {
        if let Value::Map(parts) = &mut stat {
            parts.insert(more.0.into(), more.1);
        }
        stat
    };
    let proficiency = |name: &str, value: f64| some(&format!("strength.{name}"), part(value), []);
    let left = [
        flat(of),
        attack(of),
        with(some("skills.converted", part(of.converted.0), []), ("element", element(of.converted.1))),
        some("skills.life-leech", part(life), sources(leech, &lives)),
        gain("life-on-hit", of.life_on_hit),
        gain("life-on-kill", of.life_on_kill),
        some("skills.mana-leech", part(mana), sources(leech, &manas)),
        gain("mana-on-hit", of.mana_on_hit),
        gain("mana-on-kill", of.mana_on_kill),
        some(
            "skills.onslaught",
            part(onslaught),
            sources(["equipment", "amplification", "event", "calendar"], &onslaughts),
        ),
        with(against(of), ("words", "against".into())),
        extra("auto-attack", "attack-of-skill", of.of_skills.first()),
        extra("spell-damage", "spell-of-skill", of.of_skills.get(1)),
        extra("spell-healing", "healing-of-skill", of.of_skills.get(2)),
    ];
    let critical_of = [
        some("skills.critical-chance", part(critical_chance), sources(critical, &chances)),
        by_type("critical-chances", &of.chance_of),
        some("skills.critical-damage", part(damage), sources(critical, &damages)),
        by_type("critical-damages", &of.damage_of),
    ];
    let right = [
        some("strength.cleave", part(of.cleave), []),
        accuracy(&of.accuracy),
        perfect_shot(&of.perfect_shot),
        proficiency("above-95", of.alpha),
        proficiency("below-30", of.omega),
        proficiency("armor-penetration", of.penetration),
        list("strength.pierce", of.pierce.iter().map(|&(number, value)| of_element(number, part(value)))),
    ];
    Value::map([
        ("left", there(left)),
        ("has-critical", (critical_chance > 0.0).into()),
        ("critical", there(critical_of)),
        ("right", there(right)),
    ])
}

/// Only what there is.
pub fn there(stats: impl IntoIterator<Item = Value>) -> Value {
    Value::List(stats.into_iter().filter(Value::is_true).collect())
}

fn flat(of: &Offence) -> Value {
    let [all, level, wheel] = of.flat_bonus.map(plain);
    Value::map(stat("strength.flat-bonus", all, [source("level", level), source("wheel", wheel)]))
}

fn attack(of: &Offence) -> Value {
    let [all, flat, equipment] = of.attack.map(plain);
    let parts = [
        source("flat-bonus", flat),
        source("equipment", equipment),
        of_skill(of.skill.skill, plain(of.skill.amount)),
        source("tactics", plain(of.tactics)),
    ];
    let kind = ("element", element(of.element));
    Value::map(stat("skills.attack", all, parts).into_iter().chain([kind]))
}

fn gain(name: &str, points: u16) -> Value {
    some(&format!("strength.{name}"), plain(points), [])
}

fn against(of: &Offence) -> Value {
    let beasts = of
        .against
        .beasts
        .iter()
        .map(|(name, value)| told("strength.named", part(*value), [("name", name.as_str().into())]));
    let powerful = (of.against.powerful > 0.0).then(|| part(of.against.powerful));
    let powerful = powerful.and_then(|figure| told("strength.powerful", figure, []));
    list("strength.against", beasts.chain([powerful]))
}

/// What comes from the skills, each with its own number.
fn extra(name: &str, hint: &str, of: Option<&Vec<OfSkill>>) -> Value {
    let Some(of) = of.filter(|of| !of.is_empty()) else { return Value::Nil };
    let parts = of.iter().map(|one| {
        let skill = skill_name(one.skill).unwrap_or_else(|| "strength.sources.skill".into());
        let figure = plain((one.amount * 100.0).round() / 100.0);
        told(
            &skill,
            figure,
            [
                ("hint", format!("strength.{hint}").into()),
                ("percent", percent(one.part).into()),
                ("skill", skill.as_str().into()),
            ],
        )
    });
    let parts = Value::List(parts.flatten().collect());
    let all = plain(of.iter().map(|one| one.amount).sum::<f64>().round());
    let stat = stat(&format!("strength.{name}"), all, []);
    Value::map(stat.into_iter().filter(|(name, _)| *name != "parts").chain([("parts", parts)]))
}

fn of_element(number: u8, figure: Figure) -> Option<Value> {
    let Value::Text(name) = element(number) else { return None };
    told(&format!("elements.{name}"), figure, [])
}

fn by_type(name: &str, (elements, runes, attacks): &(ElementParts, f64, f64)) -> Value {
    let spells = elements
        .iter()
        .map(|&(number, value)| told("strength.of-element", part(value), [("element", element(number))]));
    let others = [("strength.runes", *runes), ("strength.auto-attacks", *attacks)];
    let others = others.map(|(text, value)| if value > 0.0 { told(text, part(value), []) } else { None });
    match list(&format!("strength.{name}"), spells.chain(others)) {
        Value::Map(mut parts) => {
            parts.insert("words".into(), "for".into());
            Value::Map(parts)
        }
        nothing => nothing,
    }
}

/// Distances that follow each other with the same chance are one line.
fn accuracy(of: &[(u8, f64)]) -> Value {
    let mut ranges: Vec<(u8, u8, f64)> = Vec::new();
    for &(distance, hits) in of {
        match ranges.last_mut() {
            Some((_, last, same)) if last.checked_add(1) == Some(distance) && *same == hits => *last = distance,
            _ => ranges.push((distance, distance, hits)),
        }
    }
    let text = "strength.accuracy";
    if let [(_, _, hits)] = ranges[..] {
        return Value::map(stat(text, chance(hits), []));
    }
    list(
        text,
        ranges.into_iter().map(|(first, last, hits)| {
            let text = if first == last { "strength.range" } else { "strength.ranges" };
            told(text, chance(hits), [("first", u32::from(first).into()), ("last", u32::from(last).into())])
        }),
    )
}

fn perfect_shot(of: &[u16; 7]) -> Value {
    let ranges = of.iter().zip(1_u32..).filter(|(damage, _)| **damage > 0);
    let told_of = |(damage, range): (&u16, u32)| {
        told("strength.range", more(*damage), [("first", range.into()), ("hint", "strength.perfect-range".into())])
    };
    list("strength.perfect-shot", ranges.map(told_of))
}
