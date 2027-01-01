// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The weapons that can be chosen, and how far the character is with each one.

use std::collections::BTreeMap;

use kinetix_assets::{Appearances, Proficiencies};
use kinetix_protocol::WeaponSkill;
use kinetix_ui::Value;

use super::tree::Learned;
use super::{CHOICE, DATA};
use crate::game::Game;
use crate::stage::Stage;
use crate::wares::{ALL, Filter, listed, vocation};

/// Every weapon, and then each kind of them.
const KINDS: [&str; 7] = ["weapons", "axes", "clubs", "distance", "fists", "swords", "wands"];
const HANDS: [&str; 2] = ["one-handed", "two-handed"];

#[derive(Default)]
pub struct List {
    given: Option<Filter>,
}

fn path(name: &str) -> String {
    format!("{CHOICE}.{name}")
}

impl List {
    pub fn start(&mut self, stage: &mut Stage) {
        self.given = None;
        let kept = [("kind", KINDS[0].into()), ("search", "".into())];
        stage.change(CHOICE, Value::map(kept));
        stage.change(&format!("{DATA}.kinds"), listed(KINDS));
    }

    /// Shows it again when something of it changed.
    pub fn show(&mut self, is_new: bool, known: &BTreeMap<u16, WeaponSkill>, game: &Game, stage: &mut Stage) {
        let is_on = |name: &str, stage: &Stage| stage.is_true(&path(name));
        if HANDS.iter().all(|name| is_on(name, stage)) {
            // A weapon is for one hand or for both: the last choice counts.
            let before = self.given.as_ref().is_some_and(|given| given.one_handed);
            stage.change(&path(if before { HANDS[0] } else { HANDS[1] }), false.into());
        }
        let kind = stage.text(&path("kind"));
        let state = &game.state;
        let filter = Filter {
            // Only weapons teach something.
            kind: if kind == KINDS[0] { ALL.into() } else { kind },
            search: stage.text(&path("search")).trim().to_lowercase(),
            level: is_on("level", stage).then(|| state.player().level),
            vocation: is_on("vocation", stage).then(|| vocation(state.standing().vocation)),
            one_handed: is_on(HANDS[0], stage),
            two_handed: is_on(HANDS[1], stage),
            ..Filter::default()
        };
        if !is_new && self.given.as_ref() == Some(&filter) {
            return;
        }
        let rows = rows(&filter, known, &game.appearances, &game.proficiencies);
        stage.change(&format!("{DATA}.things"), rows);
        self.given = Some(filter);
    }
}

fn rows(filter: &Filter, known: &BTreeMap<u16, WeaponSkill>, files: &Appearances, trees: &Proficiencies) -> Value {
    let mut all: Vec<u16> = files.trained().map(|(id, _)| id).filter(|id| filter.allows(*id, files)).collect();
    all.sort_by_cached_key(|id| (files.name(*id).to_lowercase(), *id));
    let row = |id: u16| {
        let learned = known.get(&id).and_then(|skill| Learned::of(id, Some(skill), files, trees));
        let (level, is_mastered) = learned.map_or((0, false), |learned| (learned.level(), learned.is_mastered()));
        let star = |_| Value::from(if is_mastered { "gold" } else { "silver" });
        Value::map([
            ("id", u32::from(id).into()),
            ("name", files.name(id).into()),
            ("thing", super::thing(id)),
            ("stars", Value::List((0..level).map(star).collect())),
        ])
    };
    Value::List(all.into_iter().map(row).collect())
}
