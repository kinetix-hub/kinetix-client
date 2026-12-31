// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character hits and heals, for each second.

use std::collections::BTreeMap;

use super::recent::{Recent, Seconds};

const HOUR: usize = 3600;
/// Seconds that the value of now comes from.
const NOW: usize = 15;
const QUARTER: usize = 900;
/// Seconds between the points of the two lines: four minutes, or an hour.
const SHORT_STEP: usize = 4;
const LONG_STEP: usize = 60;

/// One of the two ways to see the numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// The last hour, and what is done now.
    Recent,
    /// Everything since the first one.
    Session,
}

/// Damage or healing.
pub struct Hits {
    /// In milliseconds, when the first one came.
    began: Option<u64>,
    seconds: Seconds,
    recent: Recent<u8>,
    session: BTreeMap<u8, u64>,
    most_recent: f64,
    most_session: f64,
}

impl Default for Hits {
    fn default() -> Self {
        Self {
            began: None,
            seconds: Seconds::new(HOUR),
            recent: Recent::new(HOUR as u64),
            session: BTreeMap::new(),
            most_recent: 0.0,
            most_session: 0.0,
        }
    }
}

impl Hits {
    /// The kind is the number of its element.
    pub fn add(&mut self, now: u64, kind: u8, amount: u32) {
        if amount == 0 {
            return;
        }
        self.began.get_or_insert(now);
        self.seconds.add(now / 1000, amount.into());
        self.recent.add(now / 1000, kind, amount.into());
        let sum = self.session.entry(kind).or_default();
        *sum = sum.saturating_add(amount.into());
        // Both only fall until the next one comes.
        self.most_recent = self.most_recent.max(self.for_a_second(Span::Recent, now));
        // The first moments would say more than anything that comes later.
        if self.began.is_some_and(|began| now >= began + 1000) {
            self.most_session = self.most_session.max(self.for_a_second(Span::Session, now));
        }
    }

    pub fn reach(&mut self, now: u64) {
        if self.began.is_some() {
            self.seconds.reach(now / 1000);
            self.recent.reach(now / 1000);
        }
    }

    pub fn for_a_second(&self, span: Span, now: u64) -> f64 {
        match (span, self.began) {
            (Span::Recent, _) => self.seconds.average(NOW, 0),
            (Span::Session, Some(began)) => {
                self.total(span) as f64 / now.saturating_sub(began).max(1000) as f64 * 1000.0
            }
            (Span::Session, None) => 0.0,
        }
    }

    pub fn most(&self, span: Span) -> f64 {
        match span {
            Span::Recent => self.most_recent,
            Span::Session => self.most_session,
        }
    }

    pub fn total(&self, span: Span) -> u64 {
        self.kinds(span).values().sum()
    }

    /// How much of each element.
    pub fn kinds(&self, span: Span) -> &BTreeMap<u8, u64> {
        match span {
            Span::Recent => self.recent.sums(),
            Span::Session => &self.session,
        }
    }

    pub fn line(&self, span: Span) -> Vec<f64> {
        line(&self.seconds, span)
    }
}

/// Four minutes by what was done at each moment, or one hour by what was done around it.
pub fn line(seconds: &Seconds, span: Span) -> Vec<f64> {
    match span {
        Span::Recent => seconds.line(NOW, 0, SHORT_STEP),
        Span::Session => seconds.line(QUARTER, 0, LONG_STEP),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_ways_to_see_are_apart() {
        let mut hits = Hits::default();
        for second in 100..200 {
            hits.add(second * 1000, 0, 30);
            hits.add(second * 1000, 1, 10);
            hits.reach(second * 1000 + 999);
        }
        assert!((hits.for_a_second(Span::Recent, 199_999) - 40.0).abs() < 1e-6);
        assert!((hits.for_a_second(Span::Session, 200_000) - 40.0).abs() < 1e-6);
        assert_eq!(hits.total(Span::Recent), 4000);
        // Two hours later only the session knows it.
        hits.reach(7_400_000);
        assert_eq!((hits.total(Span::Recent), hits.total(Span::Session)), (0, 4000));
        assert!(hits.for_a_second(Span::Recent, 7_400_000) == 0.0 && (hits.most(Span::Recent) - 40.0).abs() < 1e-6);
        assert!(hits.for_a_second(Span::Session, 7_400_000) < 1.0 && hits.most(Span::Session) >= 40.0);
        assert_eq!(hits.kinds(Span::Session), &BTreeMap::from([(0, 3000), (1, 1000)]));
    }

    #[test]
    fn nothing_is_told_before_the_first_one() {
        let mut hits = Hits::default();
        hits.add(5, 0, 0);
        hits.reach(9_000);
        assert!(hits.began.is_none() && hits.for_a_second(Span::Session, 9_000) == 0.0);
        assert!(hits.line(Span::Recent).iter().all(|number| *number == 0.0));
    }
}
