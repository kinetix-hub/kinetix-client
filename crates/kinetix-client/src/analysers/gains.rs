// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a hunt gave or cost: the loot and the supplies are added up in the same way.

use std::collections::{BTreeMap, VecDeque};

use super::recent::{POINTS, ramp};

const HOUR: u64 = 3600;
const MINUTE: u64 = 60;
/// The minutes that the value for an hour comes from.
const MINUTES: usize = 15;
/// What the oldest point of the line still needs.
const KEPT: u64 = HOUR + MINUTES as u64 * MINUTE;
/// Different things in one second are few, so these are many hours.
const MOST: usize = 40_000;

#[derive(Default)]
pub struct Gains {
    /// By the second when they came.
    things: VecDeque<(u64, u16, u64)>,
    /// What everything that is not in the list any more was worth.
    older: u64,
}

/// The numbers of now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    pub total: u64,
    pub for_an_hour: f64,
    /// How many of each thing there were in the last hour.
    pub items: BTreeMap<u16, u64>,
    /// The value for an hour at each of the last sixty minutes, from the oldest.
    pub line: Vec<f64>,
}

impl Gains {
    pub fn add(&mut self, second: u64, item: u16, count: u64) {
        let same =
            self.things.iter_mut().rev().take_while(|(at, ..)| *at == second).find(|(_, known, _)| *known == item);
        match same {
            Some((.., known)) => *known = known.saturating_add(count),
            None => self.things.push_back((second, item, count)),
        }
    }

    pub fn summary(&mut self, second: u64, price: impl Fn(u16) -> u64) -> Summary {
        while self.things.front().is_some_and(|(at, ..)| at + KEPT <= second) || self.things.len() > MOST {
            let Some((_, item, count)) = self.things.pop_front() else { break };
            self.older = self.older.saturating_add(price(item).saturating_mul(count));
        }
        let mut summary = Summary { total: self.older, ..Summary::default() };
        let mut minutes = vec![0.0; POINTS + 1 + MINUTES];
        for (at, item, count) in &self.things {
            let age = second.saturating_sub(*at);
            let value = price(*item).saturating_mul(*count);
            summary.total = summary.total.saturating_add(value);
            if age < HOUR {
                *summary.items.entry(*item).or_default() += count;
            }
            if let Some(minute) = minutes.get_mut((age / MINUTE) as usize) {
                *minute += value as f64;
            }
        }
        let for_an_hour = |ago: usize| ramp(minutes.iter().skip(ago).map(|value| value * 60.0), MINUTES);
        summary.line = (0..=POINTS).rev().map(for_an_hour).collect();
        summary.for_an_hour = summary.line.last().copied().unwrap_or_default();
        summary
    }

    /// Everything that is still in the list.
    pub fn items(&self) -> impl Iterator<Item = u16> {
        self.things.iter().map(|(_, item, _)| *item)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_is_for_an_hour_and_what_is_old_only_counts_in_the_total() {
        let mut gains = Gains::default();
        gains.add(10, 7, 2);
        gains.add(10, 7, 3);
        gains.add(10, 8, 1);
        let price = |item: u16| if item == 7 { 10 } else { 100 };
        let now = gains.summary(20, price);
        assert_eq!((now.total, &now.items), (150, &BTreeMap::from([(7, 5), (8, 1)])));
        // The newest of 15 minutes counts 2 / 16 of itself.
        assert!((now.for_an_hour - 150.0 * 60.0 / 8.0).abs() < 1e-6, "{}", now.for_an_hour);
        assert!((now.line[POINTS] - now.for_an_hour).abs() < 1e-9 && now.line[0] == 0.0);
        // The price of now is what counts.
        assert_eq!(gains.summary(20, |_| 1).total, 6);
        let later = gains.summary(10 + HOUR, price);
        assert!(later.items.is_empty() && later.total == 150 && later.for_an_hour == 0.0);
        let much_later = gains.summary(10 + KEPT, price);
        assert!(gains.things.is_empty() && much_later.total == 150);
        assert_eq!(gains.summary(9_999_999, |_| 1).total, 150);
        gains.reset();
        assert_eq!(gains.summary(9_999_999, price).total, 0);
    }
}
