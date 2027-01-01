// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player wants to see in each analyser, and what it wants to reach.

use kinetix_ui::Value;
use toml::Value as Kind;

use super::hits::Span;
use crate::layouts::Layouts;
use crate::stage::Stage;

/// Where the windows change it.
const CHOICES: &str = "layout.analysers";
const PART: &str = "analysers";
/// The most that can be written in the windows that ask for a target.
const MOST: f64 = 2_147_483_647.0;

/// What can be turned, and how it begins.
// ASSUMED(15.40): the gauge and the graph of the experience begin on, by the height that its window begins with.
const TURNED: [(&str, bool); 18] = [
    ("hunt.raw", false),
    ("loot.gauge", false),
    ("loot.graph", false),
    ("supplies.gauge", false),
    ("supplies.graph", false),
    ("impact.session", false),
    ("impact.damage-gauge", true),
    ("impact.healing-gauge", true),
    ("impact.damage-graph", true),
    ("impact.healing-graph", true),
    ("impact.kinds", true),
    ("received.session", false),
    ("received.graph", true),
    ("received.kinds", true),
    ("received.sources", true),
    ("experience.raw", false),
    ("experience.gauge", true),
    ("experience.graph", true),
];
const TARGETS: [(&str, f64); 6] = [
    // What is worth more is followed by itself. Zero for nothing.
    ("drops.least", 0.0),
    ("experience.target", 0.0),
    ("loot.target", 0.0),
    ("supplies.target", 0.0),
    ("impact.damage-target", 100.0),
    ("impact.healing-target", 100.0),
];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Choices(toml::Table);

impl Choices {
    /// Shows what the player chose before.
    pub fn open(stage: &mut Stage, layouts: &Layouts) -> Self {
        let read = layouts.read(PART);
        let chosen = |name: &str| read.as_ref().and_then(|read| read.get(name));
        for (name, first) in TURNED {
            let is_on = chosen(name).and_then(Kind::as_bool).unwrap_or(first);
            stage.change(&format!("{CHOICES}.{name}"), is_on.into());
        }
        for (name, first) in TARGETS {
            let target =
                chosen(name).and_then(|kept| kept.as_float().or_else(|| kept.as_integer().map(|it| it as f64)));
            let target = target.filter(|target| target.is_finite()).unwrap_or(first).clamp(0.0, MOST);
            stage.change(&format!("{CHOICES}.{name}"), target.into());
        }
        Self::read(stage)
    }

    /// Only what is not as it begins.
    fn read(stage: &Stage) -> Self {
        let mut chosen = toml::Table::new();
        for (name, first) in TURNED {
            let is_on = stage.is_true(&format!("{CHOICES}.{name}"));
            if is_on != first {
                chosen.insert(name.to_owned(), is_on.into());
            }
        }
        for (name, first) in TARGETS {
            let target = target(stage, name);
            if target != first {
                chosen.insert(name.to_owned(), target.into());
            }
        }
        Self(chosen)
    }

    /// Remembers what changed. It says whether something did.
    pub fn follow(&mut self, stage: &Stage, layouts: &Layouts) -> bool {
        let now = Self::read(stage);
        let is_new = now != *self;
        if is_new {
            layouts.keep(PART, (!now.0.is_empty()).then(|| Kind::Table(now.0.clone())));
            *self = now;
        }
        is_new
    }
}

pub fn is_on(stage: &Stage, name: &str) -> bool {
    stage.is_true(&format!("{CHOICES}.{name}"))
}

/// A script can write anything there.
pub fn target(stage: &Stage, name: &str) -> f64 {
    let target = stage.value(&format!("{CHOICES}.{name}"));
    target
        .number()
        .or_else(|| match &target {
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        })
        .filter(|target: &f64| target.is_finite())
        .unwrap_or_default()
        .clamp(0.0, MOST)
}

pub fn span(stage: &Stage, name: &str) -> Span {
    if is_on(stage, name) { Span::Session } else { Span::Recent }
}
