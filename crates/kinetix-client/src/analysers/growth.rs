// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The experience that a hunt gives.

use super::recent::{POINTS, Seconds};

const HOUR: f64 = 3600.0;
const QUARTER: usize = 900;
/// The second that did not end yet is left out.
const UNFINISHED: usize = 1;
const MINUTE: usize = 60;

/// One of the two kinds: before everything that changes it, and after.
pub struct Gained {
    pub total: i64,
    seconds: Seconds,
}

impl Default for Gained {
    fn default() -> Self {
        Self { total: 0, seconds: Seconds::new(POINTS * MINUTE + QUARTER + UNFINISHED) }
    }
}

impl Gained {
    pub fn add(&mut self, second: u64, amount: i64) {
        self.total = self.total.saturating_add(amount);
        self.seconds.add(second, amount);
    }

    pub fn reach(&mut self, second: u64) {
        self.seconds.reach(second);
    }

    pub fn for_an_hour(&self) -> f64 {
        (self.seconds.average(QUARTER, UNFINISHED) * HOUR).max(0.0)
    }

    /// The same at each of the last sixty minutes, from the oldest.
    pub fn line(&self) -> Vec<f64> {
        let line = self.seconds.line(QUARTER, UNFINISHED, MINUTE);
        line.into_iter().map(|average| (average * HOUR).max(0.0)).collect()
    }
}

/// The experience that a level begins with.
pub fn of_level(level: u16) -> u64 {
    let level = u64::from(level.max(1));
    (50 * (level * level * level + 17 * level - 6 * level * level - 12)) / 3
}

/// Seconds until something is reached. `None` when nothing comes.
pub fn seconds_until(missing: u64, for_an_hour: f64) -> Option<u64> {
    (for_an_hour >= 1.0).then(|| (missing as f64 * HOUR / for_an_hour).ceil() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experience_is_told_for_an_hour() {
        let mut gained = Gained::default();
        (0..=900).for_each(|second| gained.add(second, 2));
        assert!((gained.for_an_hour() - 7200.0).abs() < 1e-6, "{}", gained.for_an_hour());
        let line = gained.line();
        assert!((line[POINTS] - 7200.0).abs() < 1e-6 && line[0] == 0.0);
        // A death takes more than the hunt gave.
        gained.add(901, -1_000_000);
        gained.reach(902);
        assert_eq!((gained.for_an_hour(), gained.total), (0.0, 1802 - 1_000_000));
    }

    #[test]
    fn levels_begin_where_they_do_in_the_game() {
        assert_eq!([1, 2, 3, 8, 100, 1000].map(of_level), [0, 100, 200, 4200, 15_694_800, 16_566_949_800]);
        assert_eq!(seconds_until(7200, 3600.0), Some(7200));
        assert_eq!(seconds_until(7200, 0.0), None);
        let _ = of_level(u16::MAX);
    }
}
