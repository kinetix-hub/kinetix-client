// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The page with the two bosses that the character gets more from, and the one of the day between them.

use kinetix_assets::Races;
use kinetix_protocol::{BeastRequest, BossPlace, BossPlaces, ChosenBoss};
use kinetix_ui::Value;

use super::bosses::{Rules, progress, rank};
use super::{CHOICE, DATA, bestiary, number, put, taken};
use crate::stage::Stage;

/// The places that the character has, as the server counts them.
const PLACES: [u8; 2] = [1, 2];

/// What the player does in a place that is open and empty.
#[derive(Default)]
struct Picking {
    race: Option<u16>,
    search: String,
}

#[derive(Default)]
pub struct BossSlots {
    told: Option<Box<BossPlaces>>,
    picking: [Picking; PLACES.len()],
    gold: u64,
    is_stale: bool,
}

impl BossSlots {
    pub fn hear(&mut self, told: &BossPlaces) {
        self.told = Some(Box::new(told.clone()));
        self.is_stale = true;
    }

    pub fn refresh(&mut self) {
        self.is_stale = true;
    }

    fn at(&self, place: u8) -> Option<&BossPlace> {
        self.told.as_ref()?.places.get(usize::from(place.checked_sub(1)?))
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, races: &Races, rules: &Rules, gold: u64, stage: &mut Stage) -> Option<BeastRequest> {
        for (place, picking) in PLACES.into_iter().zip(&mut self.picking) {
            let search = stage.text(&format!("{CHOICE}.boss-search-{place}")).trim().to_lowercase();
            if search != picking.search {
                (picking.search, self.is_stale) = (search, true);
            }
            if let Some(race) = taken(stage, &format!("boss-pick-{place}")) {
                (picking.race, self.is_stale) = (Some(race), true);
            }
        }
        if std::mem::replace(&mut self.gold, gold) != gold {
            self.is_stale = true;
        }
        let chosen = taken(stage, "boss-choose").and_then(|place| self.choose(place));
        let removed = taken(stage, "boss-remove").and_then(|place| self.remove(place));
        if std::mem::take(&mut self.is_stale) {
            self.show(races, rules, stage);
        }
        chosen.or(removed)
    }

    fn choose(&mut self, place: u16) -> Option<BeastRequest> {
        let place = u8::try_from(place).ok()?;
        let picking = self.picking.get_mut(usize::from(place.checked_sub(1)?))?;
        let race = picking.race.take()?;
        self.is_stale = true;
        let can_have = self.told.as_ref()?.known.iter().any(|(known, _)| *known == race);
        (can_have && self.at(place) == Some(&BossPlace::Open(None))).then_some(BeastRequest::ChooseBoss { place, race })
    }

    fn remove(&self, place: u16) -> Option<BeastRequest> {
        let place = u8::try_from(place).ok().filter(|place| PLACES.contains(place))?;
        let Some(BossPlace::Open(Some(boss))) = self.at(place) else { return None };
        (self.gold >= boss.price.into()).then_some(BeastRequest::ChooseBoss { place, race: 0 })
    }

    fn show(&mut self, races: &Races, rules: &Rules, stage: &mut Stage) {
        let Some(told) = &self.told else { return };
        let mut known: Vec<_> = told.known.iter().map(|&(race, rank)| (races.find(race), race, rank)).collect();
        // ASSUMED(15.40): this order, which the server does not tell.
        known.sort_by_key(|(found, race, _)| (found.map_or("", |found| &*found.name), *race));
        for picking in &mut self.picking {
            let is_in_sight = |(found, race, _): &(Option<&kinetix_assets::Race>, u16, _)| {
                picking.race == Some(*race) && is_found(*found, &picking.search)
            };
            if !known.iter().any(is_in_sight) {
                picking.race = None;
            }
        }
        let slot = |place: u8, picking: &Picking| {
            let mut shown = vec![("number", number(place.into()))];
            match self.at(place) {
                Some(BossPlace::Open(Some(boss))) => {
                    shown.push(("state", "chosen".into()));
                    shown.extend(self.chosen(boss, races, rules));
                }
                Some(BossPlace::Open(None)) => {
                    let rows = known.iter().filter(|(found, ..)| is_found(*found, &picking.search));
                    let rows = rows.map(|&(found, race, its)| {
                        Value::map([
                            ("number", number(race)),
                            ("name", bestiary::name(found, race)),
                            ("look", bestiary::look(found, false)),
                            ("rank", rank(rules, its)),
                            ("is-picked", (picking.race == Some(race)).into()),
                        ])
                    });
                    shown.extend([
                        ("state", "empty".into()),
                        ("bosses", Value::List(rows.collect())),
                        ("can-choose", picking.race.is_some().into()),
                    ]);
                }
                Some(BossPlace::Closed(needed)) => {
                    shown.extend([
                        ("state", "closed".into()),
                        ("needs-points", (*needed > 0).into()),
                        ("needed", (*needed).into()),
                    ]);
                }
                None => {}
            }
            Value::map(shown)
        };
        let [first, second] = &self.picking;
        let today = match told.places {
            [_, _, BossPlace::Open(Some(boss))] => Value::map(self.chosen(&boss, races, rules)),
            _ => Value::Nil,
        };
        let filled = 100.0 * f64::from(told.points.min(told.needed)) / f64::from(told.needed.max(1));
        let shown = Value::map([
            ("points", told.points.into()),
            ("needed", told.needed.into()),
            ("filled", Value::Number(filled)),
            ("bonus", number(told.bonuses[0])),
            ("next-bonus", number(told.bonuses[1])),
            ("first", slot(PLACES[0], first)),
            ("second", slot(PLACES[1], second)),
            ("today", today),
        ]);
        put(stage, &format!("{DATA}.boss-slots"), shown);
    }

    fn chosen(&self, boss: &ChosenBoss, races: &Races, rules: &Rules) -> [(&'static str, Value); 9] {
        let race = races.find(boss.race);
        [
            ("name", bestiary::name(race, boss.race)),
            ("look", bestiary::look(race, false)),
            ("rank", rank(rules, boss.rank)),
            ("progress", progress(rules, boss.rank, boss.kills)),
            ("loot-bonus", number(boss.loot_bonus)),
            ("kill-bonus", number(boss.kill_bonus.into())),
            ("price", boss.price.into()),
            ("is-short", (self.gold < boss.price.into()).into()),
            ("is-inactive", boss.is_inactive.into()),
        ]
    }
}

fn is_found(race: Option<&kinetix_assets::Race>, search: &str) -> bool {
    search.is_empty() || race.is_some_and(|race| race.name.to_lowercase().contains(search))
}
