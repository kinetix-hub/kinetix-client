// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the shopkeepers of the game pay and ask for a thing.

use crate::wire::Fields;

type Result<T> = std::result::Result<T, &'static str>;

/// The best offers in gold among all of them. Zero when there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trade {
    /// The most that one pays for it.
    pub pays: u32,
    /// The most that one asks for it.
    pub asks: u32,
}

impl Trade {
    /// From what the files say about an object, which may have no trade at all.
    pub(crate) fn read(mut appearance: Fields<'_>) -> Result<Self> {
        let mut best = Self::default();
        while let Some((number, field)) = appearance.next_field()? {
            if number != 3 {
                continue;
            }
            let mut flags = field.message()?;
            while let Some((number, field)) = flags.next_field()? {
                if number == 40 {
                    best.compare(field.message()?)?;
                }
            }
        }
        Ok(best)
    }

    fn compare(&mut self, mut offer: Fields<'_>) -> Result<()> {
        let (mut pays, mut asks, mut is_gold) = (0, 0, true);
        while let Some((number, field)) = offer.next_field()? {
            match number {
                3 => asks = field.number()?,
                4 => pays = field.number()?,
                // Paid with other things, or with what is not a thing.
                5 | 6 => is_gold = false,
                _ => {}
            }
        }
        if is_gold {
            (self.pays, self.asks) = (self.pays.max(pays), self.asks.max(asks));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(number: u32, inside: &[u8]) -> Vec<u8> {
        let key = number << 3 | 2;
        let key = if key < 128 { vec![key as u8] } else { vec![key as u8 | 128, (key >> 7) as u8] };
        [&key[..], &[inside.len() as u8], inside].concat()
    }

    #[test]
    fn only_the_best_offers_in_gold_count() {
        let offers = [&[24, 50][..], &[24, 60, 32, 5], &[32, 9, 24, 0], &[24, 90, 40, 7], &[32, 80, 0x32, 1, 65]];
        let flags = offers.map(|offer| field(40, offer)).concat();
        let appearance = [field(3, &flags), field(4, b"potion")].concat();
        assert_eq!(Trade::read(Fields::new(&appearance)), Ok(Trade { pays: 9, asks: 60 }));
        assert_eq!(Trade::read(Fields::new(&field(4, b"wall"))), Ok(Trade::default()));
        for size in 0..appearance.len() {
            let _ = Trade::read(Fields::new(appearance.get(..size).unwrap()));
        }
    }
}
