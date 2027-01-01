// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A number of the character as its pages show it: what it is, how much, and where each part of it comes from.

use kinetix_ui::Value;

use crate::character::percent;

/// Skills that make something stronger, by the numbers that the page of the skills gives them too.
const SKILLS: [(u8, &str); 8] = [
    (1, "magic"),
    (6, "shielding"),
    (7, "distance"),
    (8, "sword"),
    (9, "club"),
    (10, "axe"),
    (11, "fist"),
    (13, "fishing"),
];

/// How much, and how it is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    sign: &'static str,
    value: f64,
    unit: &'static str,
}

/// A part of one: 0.05 is "+5%".
pub fn part(of: f64) -> Figure {
    Figure { sign: if of < 0.0 { "" } else { "+" }, value: percent(of), unit: "%" }
}

/// The same when it is not added to anything.
pub fn chance(of: f64) -> Figure {
    Figure { sign: "", ..part(of) }
}

/// What the rest is multiplied by.
pub fn times(of: f64) -> Figure {
    Figure { sign: "* ", value: percent(of), unit: "%" }
}

pub fn plain(of: impl Into<f64>) -> Figure {
    Figure { sign: "", value: of.into(), unit: "" }
}

pub fn more(of: impl Into<f64>) -> Figure {
    Figure { sign: "+", ..plain(of) }
}

impl Figure {
    fn with(self, parts: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
        let own = [("sign", self.sign.into()), ("value", self.value.into()), ("unit", self.unit.into())];
        Value::map(own.into_iter().chain(parts))
    }
}

/// Where a part comes from. Nothing of it is not said.
pub fn source(name: &str, figure: Figure) -> Option<Value> {
    let own = [("text", format!("strength.sources.{name}").into()), ("hint", format!("strength.about.{name}").into())];
    (figure.value != 0.0).then(|| figure.with(own))
}

/// The ones of `names`, each with its own number.
pub fn sources<const N: usize>(names: [&str; N], values: &[f64]) -> Vec<Option<Value>> {
    names.into_iter().zip(values).map(|(name, &value)| source(name, part(value))).collect()
}

/// For one that says more about itself than its number.
pub fn told(text: &str, figure: Figure, more: impl IntoIterator<Item = (&'static str, Value)>) -> Option<Value> {
    Some(figure.with([("text", text.into())].into_iter().chain(more)))
}

pub fn of_skill(skill: u8, figure: Figure) -> Option<Value> {
    let mut told = source("skill", figure)?;
    if let (Some(name), Value::Map(parts)) = (skill_name(skill), &mut told) {
        parts.insert("text".into(), name.into());
    }
    Some(told)
}

pub fn skill_name(skill: u8) -> Option<String> {
    SKILLS.iter().find(|(number, _)| *number == skill).map(|(_, name)| format!("strength.skills.{name}"))
}

/// A number with its parts. One alone is the number itself, so it is not said again.
pub fn stat(text: &str, figure: Figure, parts: impl IntoIterator<Item = Option<Value>>) -> Vec<(&'static str, Value)> {
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    let parts = if parts.len() > 1 { Value::List(parts) } else { Value::Nil };
    let Value::Map(own) = figure.with([]) else { return Vec::new() };
    let value = |name: &str| own.get(name).cloned().unwrap_or_default();
    vec![
        ("text", text.into()),
        ("hint", format!("{text}-hint").into()),
        ("sign", value("sign")),
        ("value", value("value")),
        ("unit", value("unit")),
        ("words", "from".into()),
        ("parts", parts),
    ]
}

/// Parts that have no number together. Without any of them it is not there.
pub fn list(text: &str, parts: impl IntoIterator<Item = Option<Value>>) -> Value {
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    if parts.is_empty() {
        return Value::Nil;
    }
    Value::map([
        ("text", text.into()),
        ("hint", format!("{text}-hint").into()),
        ("words", "from".into()),
        ("parts", Value::List(parts)),
    ])
}

/// One that is only there when it is more than nothing.
pub fn some(text: &str, figure: Figure, parts: impl IntoIterator<Item = Option<Value>>) -> Value {
    if figure.value > 0.0 { Value::map(stat(text, figure, parts)) } else { Value::Nil }
}
