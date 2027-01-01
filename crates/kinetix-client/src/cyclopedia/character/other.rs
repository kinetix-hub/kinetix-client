// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What else helps the character: the powers of its equipment, the blessings, what it drank and its better spells.

use std::collections::BTreeMap;
use std::rc::Rc;

use kinetix_assets::{Appearances, Spells};
use kinetix_protocol::{Augment, Miscellany};
use kinetix_ui::Value;

use super::offence::there;
use super::stat::{part, some, sources};
use super::{DATA, put};
use crate::character::percent;
use crate::clock;
use crate::spell_list::open_spells;
use crate::stage::Stage;

/// What can be better in a spell, by its number. The ones with less than nothing are better too.
const KINDS: [(u8, &str, Amount); 20] = [
    (1, "mana", Amount::Plain("")),
    (2, "damage", Amount::Part),
    (3, "healing", Amount::Part),
    (4, "duration", Amount::Untold),
    (5, "targets", Amount::Plain("")),
    (6, "cooldown", Amount::Plain("s")),
    (7, "group-cooldown", Amount::Plain("s")),
    (8, "area", Amount::Untold),
    (9, "sap", Amount::Part),
    (10, "range", Amount::Plain("")),
    (11, "area", Amount::Untold),
    (12, "effect", Amount::Untold),
    (13, "skill", Amount::Part),
    (14, "life-leech", Amount::Part),
    (15, "mana-leech", Amount::Part),
    (16, "critical-damage", Amount::Part),
    (17, "critical-chance", Amount::Part),
    (19, "shape", Amount::Untold),
    (20, "delay", Amount::Positive("s")),
    (21, "next-attack", Amount::Less),
];
/// Where the better spells come from, in the order of the message.
const ORIGINS: [&str; 3] = ["proficiency", "wheel", "equipment"];

#[derive(Debug, Clone, Copy)]
enum Amount {
    Part,
    Plain(&'static str),
    Positive(&'static str),
    Less,
    Untold,
}

#[derive(Default)]
pub struct OtherPage {
    told: Miscellany,
    /// Read only when a spell has to be named.
    spells: Option<Rc<Spells>>,
    is_stale: bool,
}

impl OtherPage {
    pub fn hear(&mut self, told: &Miscellany) {
        (self.told, self.is_stale) = (told.clone(), true);
    }

    pub fn update(&mut self, files: &Appearances, stage: &mut Stage) {
        if !std::mem::take(&mut self.is_stale) {
            return;
        }
        if self.spells.is_none() && self.told.augments.iter().any(|all| !all.is_empty()) {
            self.spells = Some(open_spells(stage.root()));
        }
        put(stage, &format!("{DATA}.misc"), self.shown(files));
    }

    fn shown(&self, files: &Appearances) -> Value {
        let of = &self.told;
        let [momentum, momentums @ ..] = of.momentum;
        let [transcendence, transcendences @ ..] = of.transcendence;
        let [amplification, amplifications @ ..] = of.amplification;
        let stats = there([
            some(
                "skills.momentum",
                part(momentum),
                sources(["equipment", "amplification", "wheel", "event", "calendar"], &momentums),
            ),
            some(
                "skills.transcendence",
                part(transcendence),
                sources(["equipment", "amplification", "event", "calendar"], &transcendences),
            ),
            some(
                "skills.amplification",
                part(amplification),
                sources(["equipment", "event", "calendar"], &amplifications),
            ),
        ]);
        let origins = ORIGINS.iter().zip(&of.augments).filter(|(_, augments)| !augments.is_empty());
        let origins = origins
            .map(|(origin, augments)| Value::map([("name", (*origin).into()), ("spells", self.augmented(augments))]));
        let drunk = |all: &[(u16, u32)]| {
            let told = all.iter().map(|&(item, seconds)| drink(item, seconds, files));
            if all.is_empty() { Value::Nil } else { Value::List(told.collect()) }
        };
        Value::map([
            ("stats", stats),
            ("blessings", u32::from(of.blessings.0).into()),
            ("all-blessings", u32::from(of.blessings.1).into()),
            ("origins", Value::List(origins.collect())),
            ("concoctions", drunk(&of.concoctions)),
            ("waits", drunk(&of.waits)),
        ])
    }

    /// Each spell once, with all that is better in it.
    fn augmented(&self, augments: &[Augment]) -> Value {
        let mut spells: BTreeMap<u16, Vec<Value>> = BTreeMap::new();
        for augment in augments {
            spells.entry(augment.spell).or_default().extend(improvement(augment));
        }
        let told = spells.into_iter().map(|(spell, parts)| {
            let known = self.spells.as_ref().and_then(|spells| spells.get(spell));
            let name = known.map_or_else(|| format!("#{spell}"), |spell| spell.name.clone());
            Value::map([
                ("text", "strength.named".into()),
                ("name", name.into()),
                ("hint", "strength.named-hint".into()),
                ("words", "plain".into()),
                ("parts", Value::List(parts)),
            ])
        });
        Value::List(told.collect())
    }
}

fn improvement(augment: &Augment) -> Option<Value> {
    let (_, name, how) = KINDS.iter().find(|(kind, ..)| *kind == augment.kind)?;
    let signed = |value: f64| if value < 0.0 { "" } else { "+" };
    let amount = augment.amount;
    let (sign, value, unit) = match *how {
        Amount::Part => (signed(amount), percent(amount).into(), "%"),
        Amount::Plain(unit) => (signed(amount), amount.into(), unit),
        Amount::Positive(unit) => ("+", amount.abs().into(), unit),
        Amount::Less => ("", percent(-amount).into(), "%"),
        Amount::Untold => ("", Value::Nil, ""),
    };
    Some(Value::map([
        ("text", format!("strength.kinds.{name}").into()),
        ("hint", "strength.named-hint".into()),
        ("sign", sign.into()),
        ("value", value),
        ("unit", unit.into()),
    ]))
}

fn drink(item: u16, seconds: u32, files: &Appearances) -> Value {
    let thing = Value::map([("id", u32::from(item).into()), ("count", clock::left_short(seconds).into())]);
    Value::map([("thing", thing), ("name", files.name(item).into()), ("left", clock::left(seconds).into())])
}
