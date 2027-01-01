// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! One of the places for a prey, as its frame in the window shows it.

use std::time::{Duration, Instant};

use kinetix_assets::Races;
use kinetix_protocol::{Prey, PreyBonus, PreyRenewal, PreyRequest, PreyState, Quarry};
use kinetix_ui::{Interface, Value};

use super::{MINUTE, Money, amount, bonus_name, key, left};
use crate::battle::look_of;
use crate::cyclopedia::bestiary;

/// Seconds of hunting of a prey, and between two lists that cost nothing.
const WHOLE: f64 = 7_200.0;
const WHOLE_FREE: f64 = 72_000.0;
const STARS: u8 = 10;

pub struct Slot {
    pub state: PreyState,
    pub renewal: PreyRenewal,
    /// From when a list costs nothing.
    free_at: Instant,
    /// The place in the list or the number of the creature that the player marked.
    picked: Option<u16>,
    filter: String,
}

/// Whether one creature can still be marked in the list of the other.
fn has_same_list(one: &PreyState, other: &PreyState) -> bool {
    match (one, other) {
        (PreyState::Choosing { from, .. }, PreyState::Choosing { from: other, .. }) => from == other,
        (PreyState::ChoosingAny { races, .. }, PreyState::ChoosingAny { races: other, .. }) => races == other,
        _ => false,
    }
}

impl Slot {
    pub fn told(prey: &Prey, before: Option<Self>, now: Instant) -> Self {
        let kept = before.filter(|before| has_same_list(&before.state, &prey.state));
        let (picked, filter) = kept.map(|kept| (kept.picked, kept.filter)).unwrap_or_default();
        let free_at = now + Duration::from_secs(prey.free_in.into());
        Self { state: prey.state.clone(), renewal: prey.renewal, free_at, picked, filter }
    }

    /// Nothing stays marked for the next time that the window opens.
    pub fn forget(&mut self) {
        self.picked = None;
        self.filter.clear();
    }

    pub fn pick(&mut self, creature: u16) {
        self.picked = Some(creature);
    }

    /// Returns whether the list is another.
    pub fn search(&mut self, filter: &str) -> bool {
        if self.filter == filter || !matches!(self.state, PreyState::ChoosingAny { .. }) {
            return false;
        }
        (self.filter, self.picked) = (filter.to_owned(), None);
        true
    }

    /// Goes through the names.
    pub fn step(&mut self, steps: isize, races: &Races) {
        let names = self.names(races);
        let Some(last) = names.len().checked_sub(1) else { return };
        let at = self.picked.and_then(|picked| names.iter().position(|(race, _)| *race == picked));
        let at = at.map_or(0, |at| at.saturating_add_signed(steps).min(last));
        self.picked = names.get(at).map(|(race, _)| *race);
    }

    pub fn free_in(&self, now: Instant) -> u32 {
        let left = self.free_at.saturating_duration_since(now);
        left.as_secs_f64().ceil() as u32
    }

    pub fn is_free(&self, now: Instant) -> bool {
        self.free_at <= now
    }

    /// When the time on the screen is another one.
    pub fn next_change(&self, now: Instant) -> Option<Instant> {
        let shown = u64::from(self.free_in(now));
        // A minute is over with its first second, and the last one only at the end.
        let next = (shown / MINUTE * MINUTE).saturating_sub(1);
        (shown > 0).then(|| self.free_at.checked_sub(Duration::from_secs(next))).flatten()
    }

    /// Without a prey, and without a bonus that stays for the next one.
    pub fn is_inactive(&self) -> bool {
        matches!(
            self.state,
            PreyState::Inactive | PreyState::Choosing { bonus: None, .. } | PreyState::ChoosingAny { bonus: None, .. }
        )
    }

    pub fn bonus(&self) -> Option<&PreyBonus> {
        match &self.state {
            PreyState::Active { bonus, .. } => Some(bonus),
            PreyState::Choosing { bonus, .. } | PreyState::ChoosingAny { bonus, .. } => bonus.as_ref(),
            PreyState::Locked { .. } | PreyState::Inactive => None,
        }
    }

    pub fn quarry(&self) -> Option<&Quarry> {
        match &self.state {
            PreyState::Active { quarry, .. } => Some(quarry),
            _ => None,
        }
    }

    pub fn time_left(&self) -> u16 {
        match self.state {
            PreyState::Active { left, .. } => left,
            _ => 0,
        }
    }

    /// How much of the time of the prey is left, from 0 to 100.
    pub fn percent(&self) -> f64 {
        (f64::from(self.time_left()) * 100.0 / WHOLE).min(100.0)
    }

    /// The name of the creature that is marked.
    pub fn picked_name(&self, races: &Races) -> Option<String> {
        let picked = self.picked?;
        match &self.state {
            PreyState::Choosing { from, .. } => from.get(usize::from(picked)).map(|quarry| quarry.name.clone()),
            PreyState::ChoosingAny { races: all, .. } if all.contains(&picked) => {
                races.find(picked).map(|race| race.name.to_string())
            }
            _ => None,
        }
    }

    /// What to ask the server for when the mark is confirmed.
    pub fn confirmed(&self) -> Option<PreyRequest> {
        let picked = self.picked?;
        match &self.state {
            PreyState::Choosing { from, .. } if usize::from(picked) < from.len() => {
                Some(PreyRequest::Choose(u8::try_from(picked).ok()?))
            }
            PreyState::ChoosingAny { races, .. } if races.contains(&picked) => Some(PreyRequest::ChooseAny(picked)),
            _ => None,
        }
    }

    /// The creatures that can be chosen among all of them, as the player filtered them.
    // ASSUMED(15.40): by name. The server tells them by number.
    fn names<'a>(&self, races: &'a Races) -> Vec<(u16, &'a str)> {
        let PreyState::ChoosingAny { races: all, .. } = &self.state else { return Vec::new() };
        let filter = self.filter.trim().to_lowercase();
        let known = all.iter().filter_map(|number| Some((*number, &*races.find(*number)?.name)));
        let mut names: Vec<_> = known.filter(|(_, name)| name.to_lowercase().contains(&filter)).collect();
        names.sort_by_key(|(_, name)| *name);
        names
    }

    fn caption(&self, races: &Races, interface: &Interface) -> String {
        let text = |key: &str| interface.translate(key, &[]);
        match &self.state {
            PreyState::Locked { .. } => text("prey.locked"),
            PreyState::Inactive => text("prey.inactive"),
            PreyState::Active { quarry, .. } => quarry.name.clone(),
            PreyState::Choosing { .. } | PreyState::ChoosingAny { .. } => match self.picked_name(races) {
                Some(name) => interface.translate("prey.selected", &[("name", name.into())]),
                None => text("prey.select"),
            },
        }
    }

    pub fn shown(&self, number: usize, now: Instant, races: &Races, money: Money, interface: &Interface) -> Value {
        let is_free = self.is_free(now);
        let free_in = self.free_in(now);
        let time = match self.time_left() {
            0 => String::new(),
            seconds => left(seconds.into(), interface),
        };
        let free = match free_in {
            0 => interface.translate("prey.free", &[]),
            _ if u64::from(free_in) < MINUTE => interface.translate("prey.last-minute-short", &[]),
            _ => left(free_in, interface),
        };
        let view = match &self.state {
            PreyState::Locked { .. } => "locked",
            PreyState::Inactive | PreyState::Active { .. } => "current",
            PreyState::Choosing { .. } => "list",
            PreyState::ChoosingAny { .. } => "any",
        };
        let stars = self.bonus().map_or(0, |bonus| bonus.stars);
        let picked = self.picked.filter(|_| view == "any").and_then(|picked| races.find(picked));
        let any = |pays: bool| if pays { "true" } else { "false" };
        let cells = match &self.state {
            PreyState::Choosing { from, .. } => self.cells(number, from),
            _ => Vec::new(),
        };
        let names = self.names(races).into_iter().map(|(race, name)| {
            let is_picked = self.picked == Some(race);
            Value::map([("key", key(number, race)), ("name", name.into()), ("is-picked", is_picked.into())])
        });
        Value::map([
            ("number", (number as u32).into()),
            ("view", view.into()),
            ("shows-prey", matches!(view, "locked" | "current").into()),
            ("only-store", matches!(self.state, PreyState::Locked { only_store: true }).into()),
            ("caption", self.caption(races, interface).into()),
            ("is-picked", self.confirmed().is_some().into()),
            ("look", self.quarry().map_or(Value::Nil, |quarry| look_of(&quarry.outfit))),
            ("bonus", bonus_name(self.bonus()).into()),
            ("stars", Value::List((0..STARS).map(|star| (star < stars).into()).collect())),
            ("time", time.into()),
            ("percent", self.percent().into()),
            ("free", free.into()),
            ("free-percent", (f64::from(free_in) * 100.0 / WHOLE_FREE).min(100.0).into()),
            // The price that is not paid is crossed out.
            ("usual", if is_free { amount(money.list.into()) } else { Value::Nil }),
            ("price", if is_free { 0_u32.into() } else { amount(money.list.into()) }),
            ("short-of-list", (!is_free && !money.has_list()).into()),
            ("look-of", if self.is_inactive() { "reactivate" } else { "change" }.into()),
            ("can-list", any(is_free || money.has_list()).into()),
            ("can-any", any(money.has_any()).into()),
            ("can-bonus", any(self.quarry().is_some() && money.has_bonus()).into()),
            ("renews-bonus", (self.renewal == PreyRenewal::Bonus).into()),
            ("renews-lock", (self.renewal == PreyRenewal::Lock).into()),
            ("cells", Value::List(cells)),
            ("names", Value::List(names.collect())),
            ("picked-look", bestiary::look(picked, false)),
        ])
    }

    fn cells(&self, number: usize, from: &[Quarry]) -> Vec<Value> {
        let cells = (0_u16..).zip(from).map(|(place, quarry)| {
            Value::map([
                ("key", key(number, place)),
                ("name", quarry.name.clone().into()),
                ("look", look_of(&quarry.outfit)),
                ("is-picked", (self.picked == Some(place)).into()),
            ])
        });
        cells.collect()
    }
}
