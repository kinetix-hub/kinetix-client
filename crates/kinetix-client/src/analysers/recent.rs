// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Sums of the last seconds and minutes, as the official client makes them.

use std::collections::{BTreeMap, VecDeque};

/// How many seconds a line shows, for each of its points.
pub const POINTS: usize = 60;

/// How much each of the last numbers counts: the newest the most, and the others less and less until nothing.
fn weight(place: usize, count: usize) -> f64 {
    2.0 * (count - place) as f64 / (count * (count + 1)) as f64
}

/// An average of numbers that begin with the newest. What is missing counts as nothing.
pub fn ramp(newest_first: impl Iterator<Item = f64>, count: usize) -> f64 {
    newest_first.take(count).enumerate().map(|(place, number)| number * weight(place, count)).sum()
}

/// An amount for each of the last seconds.
#[derive(Debug, Clone)]
pub struct Seconds {
    last: u64,
    amounts: VecDeque<i64>,
    most: usize,
}

impl Seconds {
    pub fn new(most: usize) -> Self {
        Self { last: 0, amounts: VecDeque::new(), most: most.max(1) }
    }

    /// Goes to a second, which begins with nothing.
    pub fn reach(&mut self, second: u64) {
        let gone = second.saturating_sub(self.last);
        if self.amounts.is_empty() || gone > self.most as u64 {
            self.amounts.clear();
            self.amounts.push_back(0);
        } else {
            self.amounts.extend((0..gone).map(|_| 0));
            self.amounts.drain(..self.amounts.len().saturating_sub(self.most));
        }
        self.last = self.last.max(second);
    }

    pub fn add(&mut self, second: u64, amount: i64) {
        self.reach(second);
        if let Some(last) = self.amounts.back_mut() {
            *last = last.saturating_add(amount);
        }
    }

    /// The amount of the last second.
    pub fn newest(&self) -> i64 {
        self.amounts.back().copied().unwrap_or_default()
    }

    /// The average for a second out of `count` of them, leaving out the last `skip`.
    pub fn average(&self, count: usize, skip: usize) -> f64 {
        ramp(self.amounts.iter().rev().skip(skip).map(|amount| *amount as f64), count)
    }

    /// The same average as it was at each of the last points, from the oldest.
    pub fn line(&self, count: usize, skip: usize, step: usize) -> Vec<f64> {
        (0..=POINTS).rev().map(|point| self.average(count, skip + point * step)).collect()
    }
}

/// How much there was of each kind in the last seconds.
#[derive(Debug, Clone)]
pub struct Recent<K> {
    window: u64,
    parts: VecDeque<(u64, K, u64)>,
    sums: BTreeMap<K, u64>,
}

/// More would be of nothing that happens in the game.
const MOST_PARTS: usize = 40_000;

impl<K: Ord + Clone> Recent<K> {
    pub fn new(window: u64) -> Self {
        Self { window, parts: VecDeque::new(), sums: BTreeMap::new() }
    }

    pub fn add(&mut self, second: u64, kind: K, amount: u64) {
        let same =
            self.parts.iter_mut().rev().take_while(|(at, ..)| *at == second).find(|(_, known, _)| *known == kind);
        match same {
            Some((.., known)) => *known = known.saturating_add(amount),
            None => self.parts.push_back((second, kind.clone(), amount)),
        }
        let sum = self.sums.entry(kind).or_default();
        *sum = sum.saturating_add(amount);
        self.reach(second);
    }

    /// Forgets what is too old.
    pub fn reach(&mut self, second: u64) {
        while let Some((at, ..)) = self.parts.front() {
            if at + self.window > second && self.parts.len() <= MOST_PARTS {
                break;
            }
            let Some((_, kind, amount)) = self.parts.pop_front() else { break };
            if let Some(sum) = self.sums.get_mut(&kind) {
                *sum = sum.saturating_sub(amount);
                if *sum == 0 {
                    self.sums.remove(&kind);
                }
            }
        }
    }

    pub fn sums(&self) -> &BTreeMap<K, u64> {
        &self.sums
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_counts_the_most() {
        let same = ramp(std::iter::repeat(7.0), 15);
        assert!((same - 7.0).abs() < 1e-9, "{same}");
        let mut seconds = Seconds::new(20);
        seconds.add(100, 120);
        assert!((seconds.average(15, 0) - 15.0).abs() < 1e-9);
        seconds.reach(101);
        assert!((seconds.average(15, 0) - 14.0).abs() < 1e-9);
        assert!((seconds.average(15, 1) - 15.0).abs() < 1e-9);
        seconds.reach(115);
        assert!(seconds.average(15, 0) == 0.0 && seconds.average(15, 1) > 0.0);
        // The clock never goes back.
        seconds.add(3, 5);
        assert_eq!(seconds.newest(), 5);
        seconds.reach(9_000_000);
        assert_eq!((seconds.newest(), seconds.amounts.len()), (0, 1));
    }

    #[test]
    fn a_line_ends_with_the_number_of_now() {
        let mut seconds = Seconds::new(3600);
        (0..500).for_each(|second| seconds.add(second, 10));
        let line = seconds.line(15, 0, 4);
        assert_eq!(line.len(), POINTS + 1);
        assert!((line[POINTS] - 10.0).abs() < 1e-9 && (line[0] - 10.0).abs() < 1e-9);
    }

    #[test]
    fn only_the_last_seconds_are_added_up() {
        let mut recent = Recent::new(10);
        recent.add(1, "fire", 5);
        recent.add(1, "ice", 1);
        recent.add(1, "fire", 5);
        recent.add(9, "ice", 2);
        assert_eq!(recent.parts.len(), 3);
        assert_eq!(recent.sums(), &BTreeMap::from([("fire", 10), ("ice", 3)]));
        recent.reach(11);
        assert_eq!(recent.sums(), &BTreeMap::from([("ice", 2)]));
        (0..60_000).for_each(|_| recent.parts.push_back((12, "ice", 1)));
        recent.reach(12);
        assert!(recent.parts.len() <= MOST_PARTS);
    }
}
