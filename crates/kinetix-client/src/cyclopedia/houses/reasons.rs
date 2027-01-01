// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Why something cannot be done with a house, by the number that the server tells.

use kinetix_protocol::HouseLimits;
use kinetix_ui::{Interface, Value};

use super::deed::Deed;
use crate::clock;

/// Until when the last rent is owed.
const DEBT: u8 = 4;
/// Too many houses, in all worlds and in this one.
const TOO_MANY: u8 = 12;
const TOO_MANY_HERE: u8 = 13;

/// Nothing when it can be done.
pub fn reason(deed: Deed, refusal: u8, is_guildhall: bool, limits: &HouseLimits, interface: &Interface) -> String {
    if refusal == 0 {
        return String::new();
    }
    let (group, last) = match deed {
        Deed::Bid => ("bid", 23),
        Deed::Accept | Deed::Reject => ("offer", 18),
        _ => ("own", 28),
    };
    if refusal > last {
        return interface.translate("houses.refusals.unknown", &[]);
    }
    let many = |count: u8| interface.translate("houses.count", &[("count", u32::from(count).into())]);
    let [here, all, guildhalls] = [0, 1, 2].map(|place: usize| {
        let of = |numbers: &[u8; 3]| numbers.get(place).copied().unwrap_or_default();
        (of(&limits.has), of(&limits.most))
    });
    let (has, most) = match (deed, refusal) {
        (Deed::Bid, TOO_MANY) if is_guildhall => guildhalls,
        (Deed::Bid, TOO_MANY) => all,
        (Deed::Bid, TOO_MANY_HERE) => here,
        _ => (0, 0),
    };
    let until = if (deed, refusal) == (Deed::Bid, DEBT) { clock::in_berlin(limits.debt_until) } else { String::new() };
    let values: [(&str, Value); 3] = [("has", many(has).into()), ("most", many(most).into()), ("until", until.into())];
    interface.translate(&format!("houses.refusals.{group}-{refusal}"), &values)
}
