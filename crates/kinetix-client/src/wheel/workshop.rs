// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Fragment Workshop: every mod that the vocation may have, and the grades of the one that is chosen.

use kinetix_protocol::GemRequest;
use kinetix_ui::Value;

use super::mods;
use super::prices::{self, Means, joined};
use super::told::Mod;
use super::view::View;
use super::words::Words;
use super::{choice, names, taken};
use crate::stage::Stage;

const IN_PAGE: usize = 30;
const KINDS: [&str; 8] = ["all", "basic", "supreme", "in-vessel", "grade-1", "grade-2", "grade-3", "grade-4"];
const GRADES: u8 = 4;
/// What each grade of a mod adds to hit points, mana and capacity.
const EACH_GRADE: u32 = 5;
const ROOM: f64 = 49.0;
/// Of the light that runs through the grades that were reached.
pub const FRAMES: u32 = 27;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Filter {
    sought: String,
    kind: usize,
    page: usize,
}

#[derive(Debug, Default)]
pub struct Workshop {
    pub chosen: Option<Mod>,
    filter: Filter,
    /// A mod that the player came here for, to be found in the list.
    wanted: Option<Mod>,
}

/// A mod and what the character has of it.
#[derive(Clone, Copy)]
struct Own {
    of: Mod,
    grade: u8,
    /// On how many gems it is.
    gems: usize,
    is_socketed: bool,
}

fn all(view: &View) -> Vec<Own> {
    // ASSUMED(15.40): the basic ones come first, each by its number.
    let basic = mods::basic_mods().map(|number| Mod { is_supreme: false, number });
    let supreme = mods::supreme_mods(view.wheel.vocation).map(|number| Mod { is_supreme: true, number });
    let own = |of: Mod| {
        let has = |gem: &&kinetix_protocol::WheelGem| {
            gem.mods().enumerate().any(|(place, number)| Mod::at(place, number) == of)
        };
        let on = view.wheel.gems.iter().filter(has);
        Own {
            of,
            grade: mods::grade(&view.wheel, of.number, of.is_supreme),
            gems: on.clone().count(),
            is_socketed: on.clone().any(|gem| view.plan.vessels.contains(&Some(gem.id))),
        }
    };
    basic.chain(supreme).map(own).collect()
}

impl Own {
    fn is_of(&self, kind: usize) -> bool {
        match kind {
            0 => true,
            1 => !self.of.is_supreme,
            2 => self.of.is_supreme,
            3 => self.is_socketed,
            _ => usize::from(self.grade) + 4 == kind,
        }
    }
}

impl Workshop {
    pub fn start(stage: &mut Stage) {
        let parts: [(&str, Value); 3] = [("mod-sought", "".into()), ("mod-kind", "all".into()), ("mod-page", 0.into())];
        for (name, value) in parts {
            stage.change(&choice(name), value);
        }
    }

    /// Shows this mod, wherever it is in the list.
    pub fn find(&mut self, of: Mod) {
        self.wanted = Some(of);
    }

    /// Returns whether something is another than it was.
    pub fn follow(&mut self, stage: &mut Stage) -> bool {
        let before = (self.chosen, self.filter.clone());
        let kind = stage.text(&choice("mod-kind"));
        let mut filter = Filter {
            sought: stage.text(&choice("mod-sought")).trim().to_owned(),
            kind: KINDS.iter().position(|name| *name == kind).unwrap_or_default(),
            page: stage.number(&choice("mod-page")).map_or(0, |page| page.max(0.0) as usize),
        };
        if (&filter.sought, filter.kind) != (&self.filter.sought, self.filter.kind) {
            filter.page = 0;
        }
        self.filter = filter;
        if let Some(of) = taken(stage, "mod").and_then(Mod::of_code) {
            self.chosen = Some(of);
        }
        before != (self.chosen, self.filter.clone()) || self.wanted.is_some()
    }

    /// The next grade of the mod that is chosen.
    pub fn improve(&self, view: &View, means: &Means) -> Option<GemRequest> {
        let of = self.chosen?;
        let price = prices::of_improving(of.is_supreme, mods::grade(&view.wheel, of.number, of.is_supreme))?;
        let can = means.has_premium && means.can_change && means.can_pay(price);
        can.then_some(GemRequest::Improve { is_supreme: of.is_supreme, number: of.number })
    }

    pub fn told(&mut self, words: &Words, view: &View, means: &Means) -> Value {
        let all = all(view);
        let is_listed = |own: &&Own, filter: &Filter| {
            own.is_of(filter.kind) && words.is_sought(&filter.sought, [(own.of, own.grade)].into_iter())
        };
        let wanted = self.wanted.take().and_then(|of| all.iter().find(|own| own.of == of));
        if let Some(own) = wanted
            && !is_listed(&own, &self.filter)
        {
            self.filter = Filter::default();
        }
        let listed: Vec<_> = all.iter().filter(|own| is_listed(own, &self.filter)).collect();
        let last = listed.len().saturating_sub(1) / IN_PAGE;
        if let Some(at) = wanted.and_then(|own| listed.iter().position(|other| other.of == own.of)) {
            (self.filter.page, self.chosen) = (at / IN_PAGE, wanted.map(|own| own.of));
        }
        self.filter.page = self.filter.page.min(last);
        let seen = listed.iter().skip(self.filter.page * IN_PAGE).take(IN_PAGE);
        // One of the page is always chosen.
        let chosen = seen.clone().find(|own| self.chosen == Some(own.of)).or_else(|| seen.clone().next());
        self.chosen = chosen.map(|own| own.of);
        let list = seen.map(|own| self.mod_told(words, own)).collect();
        let amount = |amount: usize| words.amount(amount as u64);
        let pages = if listed.is_empty() { 0 } else { last + 1 };
        let page = [
            ("page", amount((self.filter.page + 1).min(pages))),
            ("pages", amount(pages)),
            ("count", amount(listed.len())),
        ];
        let grades = view.wheel.basic_grades.iter().chain(&view.wheel.supreme_grades);
        let stats = grades.map(|(_, grade)| u32::from(*grade).min(3)).sum::<u32>() * EACH_GRADE;
        Value::map([
            ("points", words.signed_whole(mods::best_grades(&view.wheel)).into()),
            ("stats", words.signed_whole(stats).into()),
            ("chosen", chosen.map_or(Value::Nil, |own| chosen_told(words, own, means))),
            ("kinds", names(KINDS)),
            ("mods", Value::List(list)),
            ("page", words.with("workshop.page", &page).into()),
            ("last", (last as f64).into()),
        ])
    }

    pub fn write_back(&self, stage: &mut Stage) {
        if self.filter.sought.is_empty() && !stage.text(&choice("mod-sought")).trim().is_empty() {
            stage.change(&choice("mod-sought"), "".into());
        }
        let kind = KINDS.get(self.filter.kind).copied().unwrap_or("all");
        for (name, value) in [("mod-kind", Value::from(kind)), ("mod-page", (self.filter.page as f64).into())] {
            if stage.value(&choice(name)) != value {
                stage.change(&choice(name), value);
            }
        }
    }

    fn mod_told(&self, words: &Words, own: &Own) -> Value {
        let gems = words.amount(own.gems as u64);
        let has = own.gems > 0;
        let amount = |key: &str| {
            if has { words.with(key, &[("amount", gems.clone())]) } else { String::new() }
        };
        Value::map([
            ("code", (own.of.code() as f64).into()),
            ("picture", own.of.picture(own.grade, words.mod_about(own.of, own.grade), true)),
            ("is-chosen", (self.chosen == Some(own.of)).into()),
            ("is-socketed", own.is_socketed.into()),
            ("amount", amount("workshop.amount").into()),
            ("amount-hint", amount("workshop.amount-hint").into()),
        ])
    }
}

fn chosen_told(words: &Words, own: &Own, means: &Means) -> Value {
    let Own { of, grade, .. } = *own;
    // The best one is above.
    let steps = (0..GRADES).rev().map(|step| {
        let text = words.with(&format!("workshop.grade-{}", step + 1), &[("text", words.mod_text(of, step).into())]);
        Value::map([
            ("name", format!("of-{step}").into()),
            ("picture", of.picture(step, String::new(), grade >= step)),
            ("text", text.into()),
            ("is-reached", (grade >= step).into()),
            ("is-current", (grade == step).into()),
        ])
    });
    let price = prices::of_improving(of.is_supreme, grade).map_or(Value::Nil, |price| {
        let fragments = means.fragments_of(price);
        let few_gold =
            (means.gold < price.gold).then(|| words.with("workshop.few-gold", &[("gold", words.amount(price.gold))]));
        let key = if price.is_greater { "workshop.few-greater" } else { "workshop.few-lesser" };
        let few_fragments =
            (fragments < price.fragments).then(|| words.with(key, &[("count", words.amount(price.fragments))]));
        let others =
            words.reasons([(!means.has_premium, "workshop.needs-premium"), (!means.can_change, "workshop.needs-zone")]);
        Value::map([
            ("gold", words.cost(price.gold, means.gold, ROOM)),
            ("fragments", words.cost(price.fragments, fragments, ROOM)),
            ("coin", if price.is_greater { "greater-fragments" } else { "lesser-fragments" }.into()),
            ("why", joined(few_gold.into_iter().chain(few_fragments).chain([others])).into()),
        ])
    });
    Value::map([("name", words.mod_name(of).into()), ("steps", Value::List(steps.collect())), ("price", price)])
}
