// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The charms: what the character has of each one, and the creatures that they can be turned against.

use super::{MessageProblem, Result};
use crate::bytes::Input;

/// How many times a charm gets better.
const LAST_TIER: u8 = 3;
const NO_LIMIT: u8 = 0xFF;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CharmBook {
    /// What it costs to get all the points back.
    pub reset_price: u64,
    pub charms: Vec<Charm>,
    /// How many more can be used at once. `None` when there is no limit.
    pub free: Option<u8>,
    pub targets: Vec<CharmTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charm {
    pub number: u8,
    /// From 0, when the character does not have it, to 3.
    pub tier: u8,
    /// The creature that it is turned against, and what it costs to take it away.
    pub used: Option<(u16, u32)>,
}

/// A creature that is known well enough for a charm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharmTarget {
    pub race: u16,
    /// For a major charm everything must be known of it.
    pub only_minor: bool,
    /// Whether it has one already, and if that is a major one.
    pub charmed: Option<bool>,
}

impl Input<'_> {
    pub(super) fn charm_book(&mut self) -> Result<CharmBook> {
        let (reset_price, count) = (self.u64()?, self.u8()?);
        let charms = (0..count).map(|_| self.charm()).collect::<Result<_>>()?;
        let free = Some(self.u8()?).filter(|free| *free != NO_LIMIT);
        let count = self.u16()?;
        Ok(CharmBook {
            reset_price,
            charms,
            free,
            targets: (0..count).map(|_| self.charm_target()).collect::<Result<_>>()?,
        })
    }

    fn charm(&mut self) -> Result<Charm> {
        let (number, tier) = (self.u8()?, self.u8()?);
        if tier > LAST_TIER {
            return Err(MessageProblem::Value { what: "how good a charm is", value: tier.into() });
        }
        let used = if self.flag()? { Some((self.u16()?, self.u32()?)) } else { None };
        Ok(Charm { number, tier, used })
    }

    fn charm_target(&mut self) -> Result<CharmTarget> {
        let (race, only_minor) = (self.u16()?, self.flag()?);
        let charmed = if self.flag()? { Some(self.u8()? == 0) } else { None };
        Ok(CharmTarget { race, only_minor, charmed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Output;

    #[test]
    fn the_charms_come_with_the_creatures_that_they_can_be_for() {
        let bytes = Output::default().u32(7).u32(0).u8(2).u8(1).u8(2).u8(1).u16(21).u32(500).u8(24).u8(0).u8(0);
        let bytes = bytes.u8(255).u16(2).u16(21).u8(0).u8(1).u8(1).u16(34).u8(1).u8(0).done();
        let mut input = Input::new(&bytes);
        let book = input.charm_book().unwrap();
        assert!(input.left().is_empty());
        assert_eq!((book.reset_price, book.free), (7, None));
        assert_eq!(book.charms[0], Charm { number: 1, tier: 2, used: Some((21, 500)) });
        assert_eq!(book.charms[1], Charm { number: 24, tier: 0, used: None });
        let targets = [
            CharmTarget { race: 21, only_minor: false, charmed: Some(false) },
            CharmTarget { race: 34, only_minor: true, charmed: None },
        ];
        assert_eq!(book.targets, targets);
    }

    #[test]
    fn a_charm_better_than_the_best_is_refused() {
        let bytes = Output::default().u32(0).u32(0).u8(1).u8(1).u8(4).u8(0).u8(1).u16(0).done();
        assert!(Input::new(&bytes).charm_book().is_err());
    }
}
