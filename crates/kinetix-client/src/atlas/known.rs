// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server told about the world. It comes when the character enters, long before the map is opened.

use std::collections::{HashMap, HashSet};

use kinetix_core::Position;
use kinetix_protocol::{AreaShare, AtlasNews, Donated, Dweller, HouseNews, HouseState, Occurrence};

/// Much more than the world has of anything. What comes after is not kept.
const MOST: usize = 2000;
/// The grade of an area where nothing is left to discover.
const WHOLE: u8 = 3;
/// Points of interest of each subarea that can be discovered.
const POINTS: u8 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Points {
    pub total: u8,
    pub found: Vec<Position>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Not for everybody, or not yet.
    Closed,
    /// The server was asked.
    Waited,
    Found(u8, u8),
    Done,
}

#[derive(Default)]
pub struct Known {
    areas: HashMap<u16, AreaShare>,
    done: HashSet<u16>,
    left: HashSet<u16>,
    pub raids: HashSet<Position>,
    coming: HashMap<u16, u8>,
    points: HashMap<u16, Points>,
    pub passages: HashMap<Position, Vec<u16>>,
    dwellers: HashMap<u16, Vec<Dweller>>,
    donated: HashMap<u16, Donated>,
    /// What an area needs.
    pub price: u64,
    /// The subarea that the character discovers now, or 0.
    pub current: u16,
    /// The houses of the character, and the ones that anyone can bid for.
    pub own_houses: HashSet<u32>,
    pub auctioned: HashSet<u32>,
    /// How much faster the character walks in what it discovered.
    pub speed: u16,
    /// Goes up when something changes.
    pub changes: u32,
}

fn learn<K: std::hash::Hash + Eq, V>(known: &mut HashMap<K, V>, key: K, value: V) {
    if known.len() < MOST || known.contains_key(&key) {
        known.insert(key, value);
    }
}

impl Known {
    pub fn hear(&mut self, news: &AtlasNews) {
        self.changes += 1;
        match news {
            AtlasNews::Discovered { areas, done, left } => {
                self.areas = areas.iter().take(MOST).map(|area| (area.area, *area)).collect();
                self.done = done.iter().take(MOST).copied().collect();
                self.left = left.iter().take(MOST).copied().collect();
            }
            AtlasNews::Raid { at, is_on: false } => {
                self.raids.remove(at);
            }
            AtlasNews::Raid { at, is_on: true } => {
                if self.raids.len() < MOST {
                    self.raids.insert(*at);
                }
            }
            AtlasNews::AreaRaids(region, 0) | AtlasNews::SubareaRaids(region, 0) => {
                self.coming.remove(region);
            }
            AtlasNews::AreaRaids(region, raids) | AtlasNews::SubareaRaids(region, raids) => {
                learn(&mut self.coming, *region, *raids);
            }
            AtlasNews::Points { subarea, is_current, total, found } => {
                if *is_current {
                    self.current = *subarea;
                }
                learn(&mut self.points, *subarea, Points { total: *total, found: found.clone() });
            }
            AtlasNews::Passage { at, subareas } => learn(&mut self.passages, *at, subareas.clone()),
            AtlasNews::Creatures(all) => {
                for (subarea, dwellers) in all {
                    learn(&mut self.dwellers, *subarea, dwellers.clone());
                }
            }
            AtlasNews::Met { race, is_known } => {
                let all = self.dwellers.values_mut().flatten();
                all.filter(|dweller| dweller.race == *race).for_each(|dweller| dweller.is_known = *is_known);
            }
            AtlasNews::Donations { price, areas } => {
                self.price = *price;
                self.donated = areas.iter().take(MOST).map(|area| (area.area, *area)).collect();
            }
            AtlasNews::Here(subarea) => self.current = *subarea,
            AtlasNews::Speed(speed) => self.speed = *speed,
        }
    }

    pub fn hear_houses(&mut self, news: &HouseNews) {
        match news {
            HouseNews::Limits(limits) => {
                self.own_houses = limits.own.iter().take(MOST).copied().collect();
                self.auctioned = limits.auctioned.iter().take(MOST).copied().collect();
            }
            HouseNews::Listed(all) => {
                for listing in all {
                    let is_own = matches!(&listing.state, HouseState::Rented(tenancy, _) if tenancy.own.is_some());
                    let is_auctioned = matches!(listing.state, HouseState::Auctioned { .. });
                    for (known, is_one) in [(&mut self.own_houses, is_own), (&mut self.auctioned, is_auctioned)] {
                        if !is_one {
                            known.remove(&listing.house);
                        } else if known.len() < MOST {
                            known.insert(listing.house);
                        }
                    }
                }
            }
            HouseNews::Done(_) => {}
        }
    }

    pub fn is_done(&self, subarea: u16) -> bool {
        self.done.contains(&subarea)
    }

    pub fn can_discover(&self, subarea: u16) -> bool {
        self.left.contains(&subarea)
    }

    pub fn is_whole(&self, area: u16) -> bool {
        self.areas.get(&area).is_some_and(|share| share.grade == WHOLE)
    }

    /// In a hundred. `None` where there is nothing to discover.
    pub fn percent(&self, area: u16) -> Option<u8> {
        Some(self.areas.get(&area).map_or(0, |share| share.percent)).filter(|percent| *percent <= 100)
    }

    /// Raids that come soon.
    pub fn raids_of(&self, region: u16) -> u8 {
        self.coming.get(&region).copied().unwrap_or(0)
    }

    /// `is_apart` when it is not for everybody.
    pub fn progress(&self, subarea: u16, area: Option<u16>) -> Progress {
        if self.is_done(subarea) || area.is_some_and(|area| self.is_whole(area)) {
            return Progress::Done;
        }
        if !self.can_discover(subarea) {
            return Progress::Closed;
        }
        self.points.get(&subarea).map_or(Progress::Waited, |points| {
            let found = points.found.len() as u8;
            if found >= points.total.max(1) {
                Progress::Done
            } else {
                Progress::Found(found, if points.total == 0 { POINTS } else { points.total })
            }
        })
    }

    /// Every point of interest that the character found.
    pub fn found(&self) -> impl Iterator<Item = Position> {
        self.points.values().flat_map(|points| &points.found).copied()
    }

    pub fn dwellers(&self, subarea: u16, occurrence: Occurrence) -> impl Iterator<Item = Dweller> {
        let all = self.dwellers.get(&subarea).into_iter().flatten().copied();
        all.filter(move |dweller| dweller.occurrence == occurrence)
    }

    pub fn donated(&self, area: u16) -> u64 {
        self.donated.get(&area).map_or(0, |donated| donated.gold)
    }

    pub fn is_improved(&self, area: u16) -> bool {
        self.donated.get(&area).is_some_and(|donated| donated.is_improved)
    }

    /// The areas that got something, the one with more first.
    pub fn donations(&self) -> Vec<Donated> {
        let mut all: Vec<_> = self.donated.values().copied().filter(|donated| donated.gold > 0).collect();
        all.sort_by_key(|donated| (std::cmp::Reverse(donated.gold), donated.area));
        all
    }
}

#[cfg(test)]
mod tests {
    use kinetix_protocol::{HouseLimits, HouseListing, HousePlans, Tenancy};

    use super::*;

    const AT: Position = Position { x: 9, y: 9, z: 7 };

    fn told(news: &[AtlasNews]) -> Known {
        let mut known = Known::default();
        news.iter().for_each(|news| known.hear(news));
        known
    }

    #[test]
    fn a_subarea_is_closed_waited_for_found_and_then_done() {
        let share = |area, grade, percent| AreaShare { area, grade, percent };
        let discovered =
            AtlasNews::Discovered { areas: vec![share(1, 3, 100), share(2, 0, 200)], done: vec![5], left: vec![6, 7] };
        let points = AtlasNews::Points { subarea: 7, is_current: true, total: 7, found: vec![AT] };
        let known = told(&[discovered, points]);
        assert_eq!(
            [4, 5, 6, 7].map(|subarea| known.progress(subarea, None)),
            [Progress::Closed, Progress::Done, Progress::Waited, Progress::Found(1, 7)]
        );
        assert_eq!(known.progress(4, Some(1)), Progress::Done, "the whole area is");
        assert_eq!((known.percent(1), known.percent(2), known.percent(3)), (Some(100), None, Some(0)));
        assert_eq!((known.current, known.found().collect::<Vec<_>>()), (7, vec![AT]));
    }

    #[test]
    fn raids_come_and_go() {
        let raid = |is_on| AtlasNews::Raid { at: AT, is_on };
        let mut known = told(&[raid(true), AtlasNews::AreaRaids(1, 2), AtlasNews::SubareaRaids(4, 1)]);
        assert_eq!((known.raids.len(), known.raids_of(1), known.raids_of(4)), (1, 2, 1));
        known.hear(&raid(false));
        known.hear(&AtlasNews::AreaRaids(1, 0));
        assert_eq!((known.raids.len(), known.raids_of(1)), (0, 0));
    }

    #[test]
    fn a_creature_that_is_met_is_known_everywhere() {
        let rat = Dweller { race: 21, is_known: false, occurrence: Occurrence::Rare };
        let creatures = AtlasNews::Creatures(vec![(3, vec![rat]), (4, vec![rat])]);
        let known = told(&[creatures, AtlasNews::Met { race: 21, is_known: true }]);
        assert!(
            [3, 4].iter().all(|subarea| known.dwellers(*subarea, Occurrence::Rare).all(|dweller| dweller.is_known))
        );
        assert_eq!(known.dwellers(3, Occurrence::Common).count(), 0);
    }

    #[test]
    fn who_got_more_gold_comes_first() {
        let donated = |area, gold| Donated { area, is_improved: gold > 50, gold };
        let known =
            told(&[AtlasNews::Donations { price: 90, areas: vec![donated(1, 5), donated(2, 60), donated(3, 0)] }]);
        assert_eq!(known.donations().iter().map(|donated| donated.area).collect::<Vec<_>>(), [2, 1]);
        assert_eq!((known.price, known.is_improved(2), known.is_improved(1), known.donated(9)), (90, true, false, 0));
    }

    #[test]
    fn a_house_changes_its_mark_with_what_is_told_of_it() {
        let mut known = Known::default();
        let limits = HouseLimits { own: vec![1], auctioned: vec![2, 3], ..HouseLimits::default() };
        known.hear_houses(&HouseNews::Limits(limits));
        let tenancy = Tenancy { owner: "Bob".into(), paid_until: 0, own: Some((0, 0)) };
        let states = [
            (1, HouseState::Empty),
            (2, HouseState::Rented(tenancy, HousePlans::Stay)),
            (4, HouseState::Auctioned { best: None, limit: None, refusal: 0 }),
        ];
        let listed = states.map(|(house, state)| HouseListing { house, is_rentable: true, state });
        known.hear_houses(&HouseNews::Listed(listed.into()));
        assert_eq!(known.own_houses, HashSet::from([2]));
        assert_eq!(known.auctioned, HashSet::from([3, 4]));
    }
}
