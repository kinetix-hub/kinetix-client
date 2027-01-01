// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the shopkeepers of the game pay and ask for a thing.

use std::collections::HashMap;

use crate::wire::Fields;

/// The number of the kind of a weapon.
const CROSSBOW: u32 = 6;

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
    /// The object whose page of the Cyclopedia tells about this one, which may be itself. Zero for what has none.
    pub page: u16,
    pub training: Option<Training>,
}

/// What a character learns with a weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Training {
    /// The number of its tree, in the file of them.
    pub tree: u16,
    /// A crossbow, which is learned faster.
    pub is_crossbow: bool,
}

/// What a shopkeeper pays or asks for a thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deal<'a> {
    pub name: &'a str,
    pub place: &'a str,
    pub price: u32,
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
        let (mut tree, mut is_crossbow) = (None, false);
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
                    44 => best.page = u16::try_from(first(field.message()?)?).unwrap_or_default(),
                    48 => market.class = u8::try_from(first(field.message()?)?).unwrap_or(u8::MAX),
                    61 => tree = u16::try_from(first(field.message()?)?).ok(),
                    64 => is_crossbow = field.number()? == CROSSBOW,
                    62 => market.vocations |= 1_u8.checked_shl(field.number()?).unwrap_or_default() & !1,
                    63 => market.level = u16::try_from(field.number()?).unwrap_or(u16::MAX),
                    _ => {}
                }
            }
        }
        best.training = tree.map(|tree| Training { tree, is_crossbow });
        best.market = kind.map(|(kind, id)| Market { kind, id, ..market });
        Ok(best)
    }

    fn compare(&mut self, object: u16, mut offer: Fields<'_>, traders: &mut Traders) -> Result<()> {
        let (mut pays, mut asks, mut is_gold, mut name, mut place) = (0, 0, true, "", "");
        while let Some((number, field)) = offer.next_field()? {
            match number {
                1 => name = field.text()?,
                2 => place = field.text()?,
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
        if pays > 0 || asks > 0 {
            let (name, place) = (traders.names.number(name), traders.places.number(place));
            traders.offers.push(Offer { object, name, place, pays, asks, is_gold });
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

/// Names that are said many times, each one kept once.
#[derive(Debug, Default)]
struct Names {
    all: Vec<String>,
    /// Only while the files are read.
    known: HashMap<String, u16>,
}

impl Names {
    fn number(&mut self, name: &str) -> u16 {
        if let Some(number) = self.known.get(name) {
            return *number;
        }
        // The files have some hundreds of them.
        let Ok(number) = u16::try_from(self.all.len()) else { return u16::MAX };
        self.all.push(name.to_owned());
        self.known.insert(name.to_owned(), number);
        number
    }

    fn of(&self, number: u16) -> &str {
        self.all.get(usize::from(number)).map_or("", String::as_str)
    }

    fn finish(&mut self) {
        self.known = HashMap::new();
        self.all.shrink_to_fit();
    }
}

#[derive(Debug, Clone, Copy)]
struct Offer {
    object: u16,
    name: u16,
    place: u16,
    pays: u32,
    asks: u32,
    is_gold: bool,
}

/// Who buys and who sells each thing, in the order of the files.
#[derive(Debug, Default)]
pub(crate) struct Traders {
    names: Names,
    places: Names,
    offers: Vec<Offer>,
}

impl Traders {
    /// The ones who buy something.
    pub(crate) fn buyers(&self) -> Vec<&str> {
        let mut buyers: Vec<_> = self.offers.iter().filter(|offer| offer.pays > 0).map(|offer| offer.name).collect();
        buyers.sort_unstable();
        buyers.dedup();
        buyers.into_iter().map(|name| self.names.of(name)).collect()
    }

    pub(crate) fn buys(&self, name: &str, object: u16) -> bool {
        self.of(object).any(|offer| offer.pays > 0 && self.names.of(offer.name) == name)
    }

    /// Who buys a thing for gold, or who sells it.
    pub(crate) fn deals(&self, object: u16, buys: bool) -> impl Iterator<Item = Deal<'_>> {
        let price = move |offer: &Offer| if buys { offer.pays } else { offer.asks };
        self.of(object).filter(move |offer| offer.is_gold && price(offer) > 0).map(move |offer| Deal {
            name: self.names.of(offer.name),
            place: self.places.of(offer.place),
            price: price(offer),
        })
    }

    fn of(&self, object: u16) -> impl Iterator<Item = &Offer> {
        let start = self.offers.partition_point(|offer| offer.object < object);
        self.offers.get(start..).unwrap_or_default().iter().take_while(move |offer| offer.object == object)
    }

    pub(crate) fn finish(&mut self) {
        // The ones of an object keep their order.
        self.offers.sort_by_key(|offer| offer.object);
        self.offers.shrink_to_fit();
        self.names.finish();
        self.places.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(number: u32, inside: &[u8]) -> Vec<u8> {
        let key = number << 3 | 2;
        let key = if key < 128 { vec![key as u8] } else { vec![key as u8 | 128, (key >> 7) as u8] };
        let size = [inside.len() as u8 | 128, (inside.len() >> 7) as u8];
        [&key[..], &size, inside].concat()
    }

    #[test]
    fn only_the_best_offers_in_gold_count() {
        let offers = [
            &[24, 50][..],
            &[24, 60, 32, 5],
            &[10, 2, b'A', b'l', 18, 2, b'X', b'y', 32, 9, 24, 0],
            &[24, 90, 40, 7],
            &[32, 80, 0x32, 1, 65],
        ];
        let market = [
            field(36, &[8, 20, 16, 102, 24, 103]),
            field(34, &[8, 0]),
            field(48, &[8, 2]),
            field(44, &[8, 9]),
            field(61, &[8, 0xAC, 2]),
        ]
        .concat();
        // For knights and monks of level 55.
        let who = [0xF0, 3, 1, 0xF0, 3, 5, 0xF8, 3, 55, 0x80, 4, 6];
        let flags = [offers.map(|offer| field(40, offer)).concat(), market, who.to_vec()].concat();
        let appearance = [field(3, &flags), field(4, b"potion")].concat();
        let mut traders = Traders::default();
        let market = Market { kind: 20, id: 102, level: 55, vocations: 0b10_0010, is_two_handed: true, class: 2 };
        let trade = Trade {
            pays: 9,
            asks: 60,
            market: Some(market),
            page: 9,
            training: Some(Training { tree: 300, is_crossbow: true }),
        };
        assert_eq!(Trade::read(7, Fields::new(&appearance), &mut traders), Ok(trade));
        traders.finish();
        assert_eq!(traders.buyers(), ["", "Al"], "also for other things");
        let deals = [Deal { name: "", place: "", price: 5 }, Deal { name: "Al", place: "Xy", price: 9 }];
        assert!(traders.deals(7, true).eq(deals));
        assert!(traders.deals(7, false).map(|deal| deal.price).eq([50, 60]), "only for gold");
        assert_eq!(traders.deals(8, true).count(), 0);
        assert!(traders.buys("Al", 7) && !traders.buys("Al", 8) && !traders.buys("Bo", 7));
        assert_eq!(Trade::read(7, Fields::new(&field(4, b"wall")), &mut traders), Ok(Trade::default()));
        for size in 0..appearance.len() {
            let _ = Trade::read(7, Fields::new(appearance.get(..size).unwrap()), &mut traders);
        }
    }
}
