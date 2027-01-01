// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the points of the tasks buy.

use kinetix_protocol::{Outfit, TaskOffer, TaskOfferState, TaskWare};
use kinetix_ui::{Interface, Value};

use super::{Purse, amount};
use crate::battle::look_of;

/// The promotion points of each kind that can be bought.
const MOST_PROMOTIONS: u32 = 50;

/// How the client calls what the server sends without a name.
fn own_name(ware: &TaskWare) -> Option<&'static str> {
    match ware {
        TaskWare::PromotionPoint { .. } => Some("promotion-point"),
        TaskWare::ElitePromotionPoint { .. } => Some("elite-promotion-point"),
        TaskWare::WeeklyTalisman => Some("weekly-talisman"),
        TaskWare::MoreRerolls => Some("more-rerolls"),
        _ => None,
    }
}

pub fn is_for_elite(ware: &TaskWare) -> bool {
    matches!(ware, TaskWare::ElitePromotionPoint { .. } | TaskWare::WeeklyTalisman | TaskWare::MoreRerolls)
}

pub fn title(offer: &TaskOffer, interface: &Interface) -> String {
    match own_name(&offer.ware) {
        Some(name) => interface.translate(&format!("task-board.shop.{name}"), &[]),
        None => large_letters(&offer.name),
    }
}

/// Every word begins with a large one.
fn large_letters(name: &str) -> String {
    let mut before = ' ';
    let letter = |letter: char| {
        let begins = before.is_whitespace();
        before = letter;
        if begins { letter.to_uppercase().collect() } else { letter.to_string() }
    };
    name.chars().map(letter).collect::<String>()
}

fn words(offer: &TaskOffer, interface: &Interface) -> String {
    let Some(name) = own_name(&offer.ware) else { return offer.words.clone() };
    let bought = match offer.ware {
        // The number is of the one that would be bought now.
        TaskWare::PromotionPoint { bought } | TaskWare::ElitePromotionPoint { bought } => {
            u32::from(if offer.state == TaskOfferState::Owned { bought } else { bought.saturating_sub(1) })
        }
        _ => 0,
    };
    let numbers = [("bought", bought.into()), ("most", MOST_PROMOTIONS.into())];
    interface.translate(&format!("task-board.shop.{name}-words"), &numbers)
}

/// What is drawn in its frame: a thing, one over the other for a bed, somebody, or a picture of the client.
pub fn picture(ware: &TaskWare, own: Option<&Outfit>) -> Value {
    let thing = |id: u32| Value::map([("id", id.into())]);
    let dressed = |look: u32, addons: u8| {
        let colors = own.map(|own| own.colors).unwrap_or_default();
        look_of(&Outfit { look: look as u16, colors, addons, ..Outfit::default() })
    };
    let (name, value) = match ware {
        TaskWare::Item(id) => ("item", thing(*id)),
        TaskWare::Mount(look) => ("look", dressed(*look, 0)),
        TaskWare::Outfit { look, addons } => ("look", dressed(*look, *addons)),
        TaskWare::Furniture { first, second } => {
            return Value::map([("item", thing(*first)), ("second", thing(*second))]);
        }
        own => ("own", own_name(own).unwrap_or_default().into()),
    };
    Value::map([(name, value)])
}

fn hint(state: TaskOfferState, interface: &Interface) -> String {
    let why = match state {
        TaskOfferState::Ready => return String::new(),
        TaskOfferState::Unavailable => "unavailable",
        TaskOfferState::TooExpensive => "too-expensive",
        TaskOfferState::NeedsOutfit => "needs-outfit",
        TaskOfferState::Owned => "owned",
    };
    interface.translate(&format!("task-board.shop.{why}"), &[])
}

fn offer((number, offer): (u32, &TaskOffer), purse: Purse, own: Option<&Outfit>, interface: &Interface) -> Value {
    let is_elite = is_for_elite(&offer.ware);
    let has = if is_elite { purse.elite } else { purse.hunting };
    let sort = match offer.ware {
        TaskWare::Item(_) | TaskWare::Furniture { .. } => "decoration",
        TaskWare::Mount(_) => "mount",
        TaskWare::Outfit { .. } => "outfit",
        _ => "boost",
    };
    Value::map([
        ("number", number.into()),
        ("title", title(offer, interface).into()),
        ("words", words(offer, interface).into()),
        ("picture", picture(&offer.ware, own)),
        ("sort", sort.into()),
        ("price", amount(offer.price.into())),
        ("coin", if is_elite { "elite-bounty-points" } else { "hunting-task-points" }.into()),
        ("is-owned", (offer.state == TaskOfferState::Owned).into()),
        ("can-buy", (offer.state == TaskOfferState::Ready && has >= offer.price.into()).into()),
        ("hint", hint(offer.state, interface).into()),
    ])
}

pub fn shown(offers: &[TaskOffer], purse: Purse, own: Option<&Outfit>, interface: &Interface) -> Value {
    Value::List((0..).zip(offers).map(|one| offer(one, purse, own, interface)).collect())
}
