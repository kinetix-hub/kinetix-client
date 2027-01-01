// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character achieved, and what it still can.

use std::cmp::Reverse;

use kinetix_protocol::{Achieved, Achievements as Told};
use kinetix_ui::Value;

use super::{CHOICE, DATA, chosen, number, put};
use crate::clock;
use crate::stage::Stage;

const FILTERS: [&str; 3] = ["accomplished", "all", "locked"];
const ORDERS: [&str; 3] = ["name", "grade", "date"];

#[derive(Default)]
pub struct AchievementPage {
    told: Told,
    /// What the list was last made of.
    given: Option<(&'static str, &'static str)>,
}

struct Line<'a> {
    name: &'a str,
    about: &'a str,
    grade: u8,
    /// Nothing while it was not achieved.
    at: Option<u32>,
    is_secret: bool,
}

impl AchievementPage {
    pub fn hear(&mut self, told: &Told) {
        (self.told, self.given) = (told.clone(), None);
    }

    pub fn update(&mut self, files: &kinetix_assets::Achievements, stage: &mut Stage) {
        let filter = chosen(stage, &format!("{CHOICE}.achievements.filter"), &FILTERS);
        let mut order = chosen(stage, &format!("{CHOICE}.achievements.order"), &ORDERS);
        if filter == "locked" && order == "date" {
            order = ORDERS[0];
            stage.change(&format!("{CHOICE}.achievements.order"), order.into());
        }
        if self.given == Some((filter, order)) {
            return;
        }
        self.given = Some((filter, order));
        put(stage, &format!("{DATA}.achievements"), self.shown(filter, order, files));
    }

    fn shown(&self, filter: &str, order: &str, files: &kinetix_assets::Achievements) -> Value {
        let own: Vec<_> = self.told.own.iter().filter_map(|one| achieved(one, files)).collect();
        let secrets = self.told.own.iter().filter(|one| one.secret.is_some()).count();
        let grades = [1, 2, 3, 4].map(|grade| {
            let own = own.iter().filter(|line| line.grade == grade).count();
            Value::map([("grade", u32::from(grade).into()), ("stars", stars(grade)), ("own", count(own))])
        });
        let locked = || {
            let is_locked = |number| self.told.own.iter().all(|own| own.number != number);
            files.iter().filter(move |one| is_locked(one.number)).map(|one| Line {
                name: &one.name,
                about: &one.about,
                grade: one.grade,
                at: None,
                is_secret: false,
            })
        };
        let mut lines = match filter {
            "locked" => locked().collect(),
            "all" => own.into_iter().chain(locked()).collect(),
            _ => own,
        };
        lines.sort_by_cached_key(|line| line.name.to_lowercase());
        match order {
            "grade" => lines.sort_by_key(|line| Reverse(line.grade)),
            "date" => lines.sort_by_key(|line| Reverse(line.at)),
            _ => {}
        }
        let orders = if filter == "locked" { &ORDERS[..2] } else { &ORDERS };
        Value::map([
            ("points", number(self.told.points)),
            ("grades", Value::List(grades.into())),
            ("orders", Value::List(orders.iter().map(|order| (*order).into()).collect())),
            ("regular", part(self.told.own.len() - secrets, files.iter().len())),
            ("secret", part(secrets, self.told.secrets.into())),
            ("lines", Value::List(lines.iter().map(line).collect())),
        ])
    }
}

/// One that is in no place has nothing to be shown.
fn achieved<'a>(own: &'a Achieved, files: &'a kinetix_assets::Achievements) -> Option<Line<'a>> {
    let (name, about, grade) = match &own.secret {
        Some((name, about, grade)) => (name.as_str(), about.as_str(), *grade),
        None => files.find(own.number).map(|one| (&*one.name, &*one.about, one.grade))?,
    };
    Some(Line { name, about, grade, at: Some(own.at), is_secret: own.secret.is_some() })
}

fn line(line: &Line<'_>) -> Value {
    Value::map([
        ("name", line.name.into()),
        ("about", line.about.into()),
        ("stars", stars(line.grade)),
        ("is-secret", line.is_secret.into()),
        ("at", line.at.filter(|at| *at > 0).map_or(Value::Nil, |at| clock::day(at.into()).into())),
    ])
}

fn stars(grade: u8) -> Value {
    Value::List((1..=u32::from(grade.min(4))).map(Value::from).collect())
}

fn count(amount: usize) -> Value {
    Value::Number(amount as f64)
}

fn part(own: usize, all: usize) -> Value {
    let percent = if all == 0 { 0.0 } else { (own as f64 * 100.0 / all as f64).min(100.0) };
    Value::map([("own", count(own)), ("all", count(all)), ("percent", Value::Number(percent))])
}
