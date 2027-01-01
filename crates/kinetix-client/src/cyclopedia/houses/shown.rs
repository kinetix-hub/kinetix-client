// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the page says of each house in the list, and of the one that is chosen.

use kinetix_assets::House;
use kinetix_protocol::{HouseLimits, HouseListing, HousePlans, HouseState};
use kinetix_ui::{Interface, Value};

use super::deed::Deed;
use super::listing::{Entry, is_offered};
use super::reasons::reason;
use crate::clock;

fn gold(amount: u64) -> Value {
    Value::Number(amount as f64)
}

/// With few letters, in thousands or in millions.
fn short(amount: u64, interface: &Interface) -> String {
    let (amount, unit) = match amount {
        1_000_000.. => (amount / 1_000_000, " kk"),
        10_000.. => (amount / 1_000, " k"),
        _ => (amount, ""),
    };
    format!("{}{unit}", interface.number(amount as f64))
}

/// A bid has room for six digits.
fn short_bid(amount: u64, interface: &Interface) -> String {
    match amount {
        ..1_000_000 => interface.number(amount as f64),
        1_000_000..10_000_000 => format!("{} k", interface.number((amount / 1_000) as f64)),
        _ => short(amount, interface),
    }
}

/// The signs beside a house, by their places in the picture with all of them.
fn signs(house: &House, listing: Option<&HouseListing>) -> Value {
    let mut signs = Vec::new();
    if let Some(HouseState::Rented(tenancy, plans)) = listing.map(|listing| &listing.state) {
        let is_own = tenancy.own.is_some();
        if is_own {
            signs.push(("own", 5_u32));
        }
        if is_own && matches!(plans, HousePlans::Transfer { .. }) {
            signs.push(("leaving", 16));
        }
        if is_offered(plans) {
            signs.push(("offered", 17));
        }
    }
    if house.is_shop {
        signs.push(("shop", 15));
    }
    if listing.is_some_and(|listing| !listing.is_rentable) {
        signs.push(("renewed", 18));
    }
    let sign = |(name, place): (&str, u32)| Value::map([("name", name.into()), ("place", place.into())]);
    Value::List(signs.into_iter().map(sign).collect())
}

/// How a house is, in a few words.
fn status(listing: Option<&HouseListing>, interface: &Interface) -> String {
    let tr = |key: &str, values: &[(&str, Value)]| interface.translate(&format!("houses.status.{key}"), values);
    let Some(listing) = listing else { return tr("updating", &[]) };
    let mut words = vec![match &listing.state {
        HouseState::Auctioned { .. } => tr("auctioned", &[]),
        HouseState::Empty => tr("empty", &[]),
        HouseState::Rented(tenancy, _) => tr("rented", &[("name", tenancy.owner.as_str().into())]),
    }];
    if matches!(listing.state, HouseState::Auctioned { best: None, .. }) {
        words.push(tr("no-bid", &[]));
    }
    if !listing.is_rentable {
        words.push(tr("renewed", &[]));
    }
    words.join(" ")
}

pub fn row((house, listing): Entry<'_>, now: u32, interface: &Interface) -> Value {
    let best = match listing.map(|listing| &listing.state) {
        Some(HouseState::Auctioned { best: Some(best), .. }) => Value::map([
            ("bid", short_bid(best.price, interface).into()),
            ("ends", clock::left(best.ends_at.saturating_sub(now)).into()),
        ]),
        _ => Value::Nil,
    };
    Value::map([
        ("number", house.number.into()),
        ("name", (*house.name).into()),
        ("size", house.size.into()),
        ("beds", house.beds.into()),
        ("rent", short(house.rent.into(), interface).into()),
        ("whole-rent", house.rent.into()),
        ("signs", signs(house, listing)),
        ("about", (*house.about).into()),
        ("status", status(listing, interface).into()),
        ("best", best),
    ])
}

/// What can be done with the house, and why not.
fn deeds(house: &House, listing: &HouseListing, limits: &HouseLimits, interface: &Interface) -> Value {
    let mut deeds = Vec::new();
    match &listing.state {
        HouseState::Auctioned { refusal, .. } => deeds.push((Deed::Bid, *refusal)),
        HouseState::Empty => {}
        HouseState::Rented(tenancy, plans) => match (plans, tenancy.own) {
            (HousePlans::Stay, Some((leave, give))) => {
                deeds.extend([(Deed::MoveOut, leave), (Deed::Transfer, give)]);
            }
            (HousePlans::Leave { refusal: Some(refusal), .. }, _) => deeds.push((Deed::Keep, *refusal)),
            (HousePlans::Transfer { refusal, offered, .. }, _) => {
                deeds.extend(refusal.map(|refusal| (Deed::CancelTransfer, refusal)));
                if let Some((accept, reject)) = offered {
                    deeds.extend([(Deed::Accept, *accept), (Deed::Reject, *reject)]);
                }
            }
            _ => {}
        },
    }
    let deed = |(deed, refusal): (Deed, u8)| {
        Value::map([
            ("name", deed.name().into()),
            ("is-short", deed.is_short().into()),
            ("why", reason(deed, refusal, house.is_guildhall, limits, interface).into()),
        ])
    };
    Value::List(deeds.into_iter().map(deed).collect())
}

/// Everything about the house that is chosen.
pub fn about((house, listing): Entry<'_>, limits: &HouseLimits, interface: &Interface) -> Value {
    let day = |at: u32| clock::in_berlin_short(at, |month| interface.translate(&format!("houses.months.{month}"), &[]));
    let mut shown = vec![
        ("name", Value::from(&*house.name)),
        ("size", house.size.into()),
        ("beds", house.beds.into()),
        ("rent", short(house.rent.into(), interface).into()),
        ("whole-rent", house.rent.into()),
        ("is-guildhall", house.is_guildhall.into()),
        ("signs", signs(house, listing)),
        ("about", (*house.about).into()),
    ];
    let kind = match listing.map(|listing| &listing.state) {
        None => "updating",
        Some(HouseState::Empty) => "empty",
        Some(HouseState::Auctioned { best, limit, .. }) => {
            if let Some(best) = best {
                shown.push((
                    "best",
                    Value::map([
                        ("by", best.by.as_str().into()),
                        ("ends", day(best.ends_at).into()),
                        ("whole-ends", clock::in_berlin(best.ends_at).into()),
                        ("price", gold(best.price)),
                    ]),
                ));
            }
            shown.push(("limit", limit.map_or(Value::Nil, gold)));
            "auction"
        }
        Some(HouseState::Rented(tenancy, plans)) => {
            shown.push(("tenant", tenancy.owner.as_str().into()));
            shown.push(("paid", day(tenancy.paid_until).into()));
            shown.push(("whole-paid", clock::in_berlin(tenancy.paid_until).into()));
            match plans {
                HousePlans::Stay => {}
                HousePlans::Leave { date, .. } => shown.extend([
                    ("plans", "leave".into()),
                    ("date", day(*date).into()),
                    ("whole-date", clock::in_berlin(*date).into()),
                ]),
                HousePlans::Transfer { date, to, price, .. } => shown.extend([
                    ("plans", "transfer".into()),
                    ("date", day(*date).into()),
                    ("whole-date", clock::in_berlin(*date).into()),
                    ("to", to.as_str().into()),
                    ("price", gold(*price)),
                ]),
            }
            "rented"
        }
    };
    shown.push(("kind", kind.into()));
    shown.push(("deeds", listing.map_or(Value::Nil, |listing| deeds(house, listing, limits, interface))));
    Value::map(shown)
}
