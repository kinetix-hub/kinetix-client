// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which houses are in the list and in which order, as the official client has them.

use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;

use kinetix_assets::{House, Houses};
use kinetix_protocol::{HouseListing, HousePlans, HouseState};

/// What the player wants to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// Empty for the houses that the character has to do with.
    pub town: String,
    pub state: String,
    pub sort: String,
    pub kind: String,
}

impl Default for Filter {
    fn default() -> Self {
        // ASSUMED(15.40): what is chosen at first.
        let [state, sort, kind] = ["all", "name", "houses"].map(str::to_owned);
        Self { town: String::new(), state, sort, kind }
    }
}

pub const STATES: [&str; 3] = ["all", "auctioned", "rented"];
pub const SORTS: [&str; 5] = ["name", "size", "rent", "bid", "end"];
pub const GUILDHALLS: &str = "guildhalls";

/// Whether the character has to do with it: it lives there, is about to, or has the best bid.
pub fn is_mine(listing: &HouseListing) -> bool {
    match &listing.state {
        HouseState::Auctioned { limit, .. } => limit.is_some(),
        HouseState::Empty => false,
        HouseState::Rented(tenancy, plans) => tenancy.own.is_some() || is_offered(plans),
    }
}

pub fn is_offered(plans: &HousePlans) -> bool {
    matches!(plans, HousePlans::Transfer { offered: Some(_), .. })
}

impl Filter {
    fn sees(&self, house: &House, listing: Option<&HouseListing>) -> bool {
        let is_there = if self.town.is_empty() { listing.is_some_and(is_mine) } else { *house.town == *self.town };
        let state = listing.map(|listing| &listing.state);
        is_there
            && house.is_guildhall == (self.kind == GUILDHALLS)
            && match self.state.as_str() {
                "auctioned" => matches!(state, Some(HouseState::Auctioned { .. })),
                "rented" => matches!(state, Some(HouseState::Rented(..))),
                _ => true,
            }
    }

    fn compare(&self, one: Entry<'_>, other: Entry<'_>) -> Ordering {
        let by = |key: fn(&House) -> u32| key(one.0).cmp(&key(other.0));
        let order = match self.sort.as_str() {
            "size" => by(|house| house.size),
            "rent" => by(|house| house.rent),
            "bid" => bid(one).cmp(&bid(other)),
            "end" => end(one).cmp(&end(other)),
            _ => Ordering::Equal,
        };
        order.then_with(|| natural(&one.0.name, &other.0.name))
    }
}

pub type Entry<'a> = (&'a House, Option<&'a HouseListing>);

/// Auctions first, then who has a tenant, then the empty ones and at last the ones that nothing is known of.
fn rank((_, listing): Entry<'_>) -> u8 {
    match listing.map(|listing| &listing.state) {
        Some(HouseState::Auctioned { .. }) => 0,
        Some(HouseState::Rented(..)) => 1,
        Some(HouseState::Empty) => 2,
        None => 3,
    }
}

fn best((_, listing): Entry<'_>) -> Option<(u64, u32)> {
    match &listing?.state {
        HouseState::Auctioned { best, .. } => best.as_ref().map(|best| (best.price, best.ends_at)),
        _ => None,
    }
}

/// The highest bid first.
fn bid(entry: Entry<'_>) -> impl Ord {
    let best = best(entry);
    (rank(entry), best.is_none(), best.map(|(price, _)| Reverse(price)))
}

/// What ends sooner first.
fn end(entry: Entry<'_>) -> impl Ord {
    let best = best(entry);
    (rank(entry), best.is_none(), best.map(|(_, ends_at)| ends_at))
}

/// By letters, with the numbers in a name as numbers.
pub fn natural(one: &str, other: &str) -> Ordering {
    let parts = |name: &str| {
        let mut parts: Vec<(Option<u64>, String)> = Vec::new();
        for letter in name.to_lowercase().chars() {
            match (letter.to_digit(10), parts.last_mut()) {
                (Some(digit), Some((Some(number), _))) => {
                    *number = number.saturating_mul(10).saturating_add(digit.into());
                }
                (Some(digit), _) => parts.push((Some(digit.into()), String::new())),
                (None, Some((None, text))) => text.push(letter),
                (None, _) => parts.push((None, letter.to_string())),
            }
        }
        parts
    };
    parts(one).cmp(&parts(other))
}

/// The houses that the player wants to see, in the order that it wants.
pub fn listed<'a>(filter: &Filter, houses: &'a Houses, told: &'a HashMap<u32, HouseListing>) -> Vec<Entry<'a>> {
    let all = houses.iter().map(|house| (house, told.get(&house.number)));
    let mut seen: Vec<_> = all.filter(|(house, listing)| filter.sees(house, *listing)).collect();
    seen.sort_by(|one, other| filter.compare(*one, *other));
    seen
}
