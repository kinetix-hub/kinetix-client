// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The damage that the character takes, of which kind and by whom.

use std::collections::BTreeMap;

use super::hits::{Span, line};
use super::recent::{Recent, Seconds};

const HOUR: usize = 3600;
/// Less than in the damage that the character does.
const RECENT: u64 = 300;
/// The ones that hit the most.
const SHOWN: usize = 5;
/// Names in a session. More than there are kinds of monsters in a hunt.
const MOST_SOURCES: usize = 500;

type Kinds = BTreeMap<u8, u64>;

/// Someone who hit the character, and how much of each element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub total: u64,
    pub kinds: Kinds,
}

pub struct Received {
    seconds: Seconds,
    recent: Recent<(String, u8)>,
    session: BTreeMap<String, Kinds>,
    /// The most in one second.
    pub most: u64,
}

impl Default for Received {
    fn default() -> Self {
        Self { seconds: Seconds::new(HOUR), recent: Recent::new(RECENT), session: BTreeMap::new(), most: 0 }
    }
}

impl Received {
    pub fn add(&mut self, second: u64, kind: u8, amount: u32, from: &str) {
        if amount == 0 {
            return;
        }
        self.seconds.add(second, amount.into());
        self.most = self.most.max(self.seconds.newest().unsigned_abs());
        // Everyone after the last name that fits is told together.
        let is_new = !self.session.contains_key(from) && self.session.len() >= MOST_SOURCES;
        let from = if is_new { String::new() } else { from.to_owned() };
        self.recent.add(second, (from.clone(), kind), amount.into());
        let sum = self.session.entry(from).or_default().entry(kind).or_default();
        *sum = sum.saturating_add(amount.into());
    }

    pub fn reach(&mut self, second: u64) {
        self.seconds.reach(second);
        self.recent.reach(second);
    }

    /// How much of each element, whoever it came from.
    pub fn kinds(&self, span: Span) -> Kinds {
        let mut kinds = Kinds::new();
        let mut add = |kind: u8, amount: u64| *kinds.entry(kind).or_default() += amount;
        match span {
            Span::Recent => self.recent.sums().iter().for_each(|((_, kind), amount)| add(*kind, *amount)),
            Span::Session => self.session.values().flatten().for_each(|(kind, amount)| add(*kind, *amount)),
        }
        kinds
    }

    /// The ones that hit the most, from the greatest.
    pub fn sources(&self, span: Span) -> Vec<Source> {
        let mut sources: Vec<Source> = Vec::new();
        let mut add = |name: &str, kind: u8, amount: u64| {
            let is_same = sources.last().is_some_and(|last| last.name == name);
            if !is_same {
                sources.push(Source { name: name.to_owned(), total: 0, kinds: Kinds::new() });
            }
            if let Some(source) = sources.last_mut() {
                source.total += amount;
                source.kinds.insert(kind, amount);
            }
        };
        match span {
            Span::Recent => self.recent.sums().iter().for_each(|((name, kind), amount)| add(name, *kind, *amount)),
            Span::Session => {
                for (name, kinds) in &self.session {
                    kinds.iter().for_each(|(kind, amount)| add(name, *kind, *amount));
                }
            }
        }
        sources.sort_by_key(|source| std::cmp::Reverse(source.total));
        sources.truncate(SHOWN);
        sources
    }

    pub fn line(&self, span: Span) -> Vec<f64> {
        line(&self.seconds, span)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_hits_the_most_comes_first() {
        let mut received = Received::default();
        for (second, kind, amount, from) in
            [(1, 0, 10, "Rat"), (1, 0, 50, "Dragon"), (1, 1, 200, "Dragon"), (400, 0, 20, "Rat"), (400, 0, 0, "Bug")]
        {
            received.add(second, kind, amount, from);
        }
        received.reach(400);
        assert_eq!(received.most, 260);
        let names = |span| received.sources(span).into_iter().map(|source| (source.name, source.total)).collect();
        let recent: Vec<_> = names(Span::Recent);
        assert_eq!(recent, [("Rat".to_owned(), 20)]);
        let session: Vec<_> = names(Span::Session);
        assert_eq!(session, [("Dragon".to_owned(), 250), ("Rat".to_owned(), 30)]);
        assert_eq!(received.kinds(Span::Session), Kinds::from([(0, 80), (1, 200)]));
        assert_eq!(received.sources(Span::Session)[0].kinds, Kinds::from([(0, 50), (1, 200)]));
    }

    #[test]
    fn names_without_end_are_told_together() {
        let mut received = Received::default();
        (0..900).for_each(|number| received.add(1, 0, 1, &format!("Player {number}")));
        assert_eq!(received.session.len(), MOST_SOURCES + 1);
        let first = &received.sources(Span::Session)[0];
        assert_eq!((first.name.as_str(), first.total, received.kinds(Span::Session)[&0]), ("", 400, 900));
    }
}
