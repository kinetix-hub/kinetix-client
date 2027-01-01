// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the shopkeepers of the game pay and ask for a thing.

use crate::wire::Fields;

type Result<T> = std::result::Result<T, &'static str>;

/// How the market knows a thing. What it does not trade has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Market {
    /// The number of its kind.
    pub kind: u8,
    /// The number that the market uses for it.
    pub id: u16,
    /// The least level of who uses it.
    pub level: u16,
    /// Who uses it: one bit for each vocation, by its number. Zero for anyone.
    pub vocations: u8,
    /// Takes both hands.
    pub is_two_handed: bool,
    /// What tells how far its tier goes. Zero for what has none.
    pub class: u8,
}

/// The best offers in gold among all of them. Zero when there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trade {
    /// The most that one pays for it.
    pub pays: u32,
    /// The most that one asks for it.
    pub asks: u32,
    pub market: Option<Market>,
}

impl Market {
    fn read(mut fields: Fields<'_>) -> Result<(u8, u16)> {
        let (mut kind, mut id) = (0, 0);
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1 => kind = u8::try_from(field.number()?).map_err(|_| "a kind of the market is too large")?,
                2 => id = u16::try_from(field.number()?).map_err(|_| "a number of the market is too large")?,
                _ => {}
            }
        }
        Ok((kind, id))
    }
}

impl Trade {
    /// From what the files say about an object, which may have no trade at all.
    pub(crate) fn read(object: u16, mut appearance: Fields<'_>, traders: &mut Traders) -> Result<Self> {
        let (mut best, mut market, mut kind) = (Self::default(), Market::default(), None);
        while let Some((number, field)) = appearance.next_field()? {
            if number != 3 {
                continue;
            }
            let mut flags = field.message()?;
            while let Some((number, field)) = flags.next_field()? {
                match number {
                    // Both hands are the place without a number.
                    34 => market.is_two_handed = first(field.message()?)? == 0,
                    36 => kind = Some(Market::read(field.message()?)?),
                    40 => best.compare(object, field.message()?, traders)?,
                    48 => market.class = u8::try_from(first(field.message()?)?).unwrap_or(u8::MAX),
                    62 => market.vocations |= 1_u8.checked_shl(field.number()?).unwrap_or_default() & !1,
                    63 => market.level = u16::try_from(field.number()?).unwrap_or(u16::MAX),
                    _ => {}
                }
            }
        }
        best.market = kind.map(|(kind, id)| Market { kind, id, ..market });
        Ok(best)
    }

    fn compare(&mut self, object: u16, mut offer: Fields<'_>, traders: &mut Traders) -> Result<()> {
        let (mut pays, mut asks, mut is_gold, mut name) = (0, 0, true, "");
        while let Some((number, field)) = offer.next_field()? {
            match number {
                1 => name = field.text()?,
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
        if pays > 0 {
            traders.add(object, name);
        }
        Ok(())
    }
}

fn first(mut fields: Fields<'_>) -> Result<u32> {
    while let Some((number, field)) = fields.next_field()? {
        if number == 1 {
            return field.number();
        }
    }
    Ok(0)
}

/// Who buys each thing.
#[derive(Debug, Default)]
pub(crate) struct Traders {
    names: Vec<String>,
    /// The object, and the place of who buys it among the names.
    buys: Vec<(u16, u16)>,
}

impl Traders {
    fn add(&mut self, object: u16, name: &str) {
        let known = self.names.iter().position(|known| known == name);
        let place = known.unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        });
        if let Ok(place) = u16::try_from(place) {
            self.buys.push((object, place));
        }
    }

    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    pub(crate) fn buys(&self, name: &str, object: u16) -> bool {
        let who = self.names.iter().position(|known| known == name);
        who.is_some_and(|who| self.buys.iter().any(|&(what, by)| what == object && usize::from(by) == who))
    }

    pub(crate) fn finish(&mut self) {
        self.names.shrink_to_fit();
        self.buys.shrink_to_fit();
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
        let offers = [
            &[24, 50][..],
            &[24, 60, 32, 5],
            &[10, 2, b'A', b'l', 32, 9, 24, 0],
            &[24, 90, 40, 7],
            &[32, 80, 0x32, 1, 65],
        ];
        let market = [field(36, &[8, 20, 16, 102, 24, 103]), field(34, &[8, 0]), field(48, &[8, 2])].concat();
        // For knights and monks of level 55.
        let who = [0xF0, 3, 1, 0xF0, 3, 5, 0xF8, 3, 55];
        let flags = [offers.map(|offer| field(40, offer)).concat(), market, who.to_vec()].concat();
        let appearance = [field(3, &flags), field(4, b"potion")].concat();
        let mut traders = Traders::default();
        let market = Market { kind: 20, id: 102, level: 55, vocations: 0b10_0010, is_two_handed: true, class: 2 };
        let trade = Trade { pays: 9, asks: 60, market: Some(market) };
        assert_eq!(Trade::read(7, Fields::new(&appearance), &mut traders), Ok(trade));
        assert_eq!(traders.names(), ["", "Al"], "also for other things");
        assert!(traders.buys("Al", 7) && !traders.buys("Al", 8) && !traders.buys("Bo", 7));
        assert_eq!(Trade::read(7, Fields::new(&field(4, b"wall")), &mut traders), Ok(Trade::default()));
        for size in 0..appearance.len() {
            let _ = Trade::read(7, Fields::new(appearance.get(..size).unwrap()), &mut traders);
        }
    }
}
