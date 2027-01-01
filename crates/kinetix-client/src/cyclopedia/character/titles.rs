// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The titles that the character can show after its name.

use kinetix_protocol::{Order, ProfilePage, Title};
use kinetix_ui::Value;

use super::{CHOICE, DATA, OWN, chosen, put, take};
use crate::stage::Stage;

const FILTERS: [&str; 5] = ["all", "permanent", "temporary", "unlocked", "locked"];

#[derive(Debug, Clone, PartialEq)]
struct Given {
    filter: &'static str,
    search: String,
    /// The line that was chosen, by the number of its title.
    line: f64,
}

#[derive(Default)]
pub struct TitlePage {
    all: Vec<Title>,
    /// The number of the one that is shown, or 0.
    worn: u8,
    given: Option<Given>,
}

/// One that lasts only for a time can be chosen before it is unlocked, and waits for it.
fn can_be_chosen(title: &Title) -> bool {
    !title.is_permanent || title.is_unlocked
}

impl TitlePage {
    pub fn hear(&mut self, worn: u8, all: &[Title]) {
        (self.all, self.worn, self.given) = (all.to_vec(), worn, None);
        // The official list puts them in order without looking at capital letters.
        self.all.sort_by_cached_key(|title| title.name.to_lowercase());
    }

    /// Returns what was asked for: to show another title, or none with 0.
    pub fn update(&mut self, stage: &mut Stage) -> Vec<Order> {
        let wanted = take(stage, "title").and_then(|number| number.number());
        let wanted = wanted.and_then(|wanted| {
            let allowed = self.all.iter().filter(|title| can_be_chosen(title)).map(|title| title.number);
            allowed.chain([0]).find(|number| f64::from(*number) == wanted)
        });
        let given = Given {
            filter: chosen(stage, &format!("{CHOICE}.titles.filter"), &FILTERS),
            search: stage.text(&format!("{CHOICE}.titles.search")).to_lowercase(),
            line: stage.value(&format!("{CHOICE}.titles.line")).number().unwrap_or_default(),
        };
        if self.given.as_ref() != Some(&given) {
            put(stage, &format!("{DATA}.titles"), self.shown(&given));
            self.given = Some(given);
        }
        let Some(number) = wanted.filter(|number| *number != self.worn) else { return Vec::new() };
        // The name of the page is asked for too, because the title is under it.
        vec![Order::ShowTitle(number), Order::Profile { player: OWN, page: ProfilePage::Base }]
    }

    fn shown(&self, given: &Given) -> Value {
        let worn = self.all.iter().find(|title| title.number == self.worn);
        let passes = |title: &&Title| {
            let is_of_kind = match given.filter {
                "permanent" => title.is_permanent,
                "temporary" => !title.is_permanent,
                "unlocked" => title.is_unlocked,
                "locked" => !title.is_unlocked,
                _ => true,
            };
            is_of_kind && title.name.to_lowercase().contains(&given.search)
        };
        let line = |title: &Title| {
            let is_chosen = f64::from(title.number) == given.line;
            Value::map([
                ("number", u32::from(title.number).into()),
                ("name", title.name.as_str().into()),
                ("about", title.about.as_str().into()),
                ("permanent", mark(title.is_permanent)),
                ("unlocked", mark(title.is_unlocked)),
                ("is-worn", (title.number == self.worn).into()),
                ("is-chosen", is_chosen.into()),
                ("can-be-chosen", (is_chosen && can_be_chosen(title)).into()),
            ])
        };
        Value::map([
            ("worn", worn.map_or(Value::Nil, |title| title.name.as_str().into())),
            ("is-waiting", worn.is_some_and(|title| !title.is_unlocked).into()),
            ("lines", Value::List(self.all.iter().filter(passes).map(line).collect())),
        ])
    }
}

fn mark(is_so: bool) -> Value {
    if is_so { "yes" } else { "no" }.into()
}
