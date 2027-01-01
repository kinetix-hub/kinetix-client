// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player does with a house: what is filled in, what is wrong with it and what the server is asked for.

use kinetix_assets::House;
use kinetix_protocol::{HouseListing, HousePlans, HouseRequest, HouseState};
use kinetix_ui::{Interface, Value};

use super::super::{CHOICE, put};
use crate::clock;
use crate::stage::Stage;

/// More than this cannot be bid.
const MOST: u64 = 10_000_000_000;
/// Seconds of the days from which one can be picked.
const FARTHEST: u32 = 30 * DAY;
const DAY: u32 = 86_400;
/// Characters of a name.
const LONGEST: usize = 29;

/// By the numbers of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Bid,
    MoveOut,
    Transfer,
    Keep,
    CancelTransfer,
    Accept,
    Reject,
}

impl Deed {
    const ALL: [(Self, u8, &str); 7] = [
        (Self::Bid, 1, "bid"),
        (Self::MoveOut, 2, "move-out"),
        (Self::Transfer, 3, "transfer"),
        (Self::Keep, 4, "keep"),
        (Self::CancelTransfer, 5, "cancel-transfer"),
        (Self::Accept, 6, "accept"),
        (Self::Reject, 7, "reject"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(deed, ..)| *deed == self).map_or("", |(_, _, name)| name)
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, _, own)| *own == name).map(|(deed, ..)| *deed)
    }

    pub fn numbered(number: u8) -> Option<Self> {
        Self::ALL.iter().find(|(_, own, _)| *own == number).map(|(deed, ..)| *deed)
    }

    /// Its button is narrower, as its name is short.
    pub fn is_short(self) -> bool {
        matches!(self, Self::Bid | Self::MoveOut | Self::Transfer)
    }

    /// A day is picked for it.
    fn has_date(self) -> bool {
        matches!(self, Self::MoveOut | Self::Transfer)
    }
}

/// What the character can pay with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Money {
    pub bank: u64,
    pub guild: u64,
}

fn choice(name: &str) -> String {
    format!("{CHOICE}.houses.{name}")
}

fn gold(amount: u64) -> Value {
    Value::Number(amount as f64)
}

/// The best bid and the most that the character would pay, when the best one is its own.
fn bids(listing: Option<&HouseListing>) -> (Option<u64>, u64) {
    match listing.map(|listing| &listing.state) {
        Some(HouseState::Auctioned { best, limit, .. }) => {
            (best.as_ref().map(|best| best.price), limit.unwrap_or_default())
        }
        _ => (None, 0),
    }
}

/// What is filled in, which begins as the official client fills it in.
pub fn begin(deed: Deed, listing: Option<&HouseListing>, now: u32, stage: &mut Stage) {
    if deed == Deed::Bid {
        let (best, own) = bids(listing);
        let best = best.map_or(0, |best| best + 1);
        stage.change(&choice("limit"), gold(own.max(best)));
    }
    if deed.has_date() {
        let (year, month, day) = clock::berlin_day(now.saturating_add(DAY));
        for (name, number) in [("year", year), ("month", month), ("day", day)] {
            stage.change(&choice(name), number.into());
        }
        let years = [year, year + 1].map(Value::from);
        stage.change(&format!("{}.years", super::DATA), Value::List(years.into()));
        stage.change(&format!("{}.months", super::DATA), Value::List((1..=12_u32).map(Value::from).collect()));
    }
    stage.change(&choice("price"), 0_u32.into());
    for name in ["to", "read"] {
        stage.change(&choice(name), Value::Nil);
    }
}

/// The form as it is filled in now.
pub struct Form {
    pub deed: Deed,
    limit: u64,
    date: Option<u32>,
    to: String,
    price: u64,
    /// What is wrong with each part, for the windows.
    pub wrong: Wrong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wrong {
    pub limit: Option<&'static str>,
    pub date: Option<&'static str>,
    pub to: bool,
    pub read: bool,
}

impl Form {
    pub fn read(
        deed: Deed,
        house: &House,
        listing: Option<&HouseListing>,
        money: Money,
        now: u32,
        stage: &mut Stage,
    ) -> Self {
        let whole = |name: &str| stage.number(&choice(name)).unwrap_or_default().max(0.0) as u64;
        let [limit, price] = ["limit", "price"].map(whole);
        let [year, month, day] = ["year", "month", "day"].map(|name| whole(name) as u32);
        let to: String = stage.text(&choice("to")).trim().chars().take(LONGEST).collect();
        let is_read = stage.is_true(&choice("read"));
        let mut wrong = Wrong::default();
        let mut date = None;
        if deed.has_date() {
            let days = clock::days_of(year, month);
            put(stage, &format!("{}.days", super::DATA), Value::List((1..=days).map(Value::from).collect()));
            if day > days {
                stage.change(&choice("day"), 1_u32.into());
            }
            // ASSUMED(15.40): the day is told by its server save, which is at ten in Berlin.
            date = clock::berlin_morning(year, month, if day > days { 1 } else { day });
            wrong.date = match date {
                Some(date) if date > now.saturating_add(FARTHEST) => Some("far"),
                Some(date) if date > now => None,
                _ => Some("past"),
            };
        }
        if deed == Deed::Bid {
            let (best, own) = bids(listing);
            let can_pay = |account: u64| limit <= account.saturating_add(own);
            wrong.limit = if !can_pay(money.bank) && !(house.is_guildhall && can_pay(money.guild)) {
                Some("poor")
            } else if limit > MOST {
                Some("high")
            } else if limit > 0 && best.is_some_and(|best| limit <= best) {
                Some("low")
            } else {
                None
            };
        }
        if deed == Deed::Transfer {
            (wrong.to, wrong.read) = (to.is_empty(), house.is_guildhall && !is_read);
        }
        Self { deed, limit, date, to, price, wrong }
    }

    pub fn can_be_sent(&self) -> bool {
        let wrong = &self.wrong;
        // A bid that is too low is only warned about.
        wrong.limit.is_none_or(|limit| limit == "low") && wrong.date.is_none() && !wrong.to && !wrong.read
    }

    pub fn request(&self, house: u32) -> HouseRequest {
        let date = self.date.unwrap_or_default();
        match self.deed {
            Deed::Bid => HouseRequest::Bid { house, limit: self.limit },
            Deed::MoveOut => HouseRequest::MoveOut { house, date },
            Deed::Transfer => HouseRequest::Transfer { house, date, to: self.to.clone(), price: self.price },
            Deed::Keep => HouseRequest::Keep(house),
            Deed::CancelTransfer => HouseRequest::CancelTransfer(house),
            Deed::Accept => HouseRequest::Accept(house),
            Deed::Reject => HouseRequest::Reject(house),
        }
    }

    /// What the player has to agree with.
    pub fn question(&self, house: &House, listing: Option<&HouseListing>, interface: &Interface) -> String {
        let (mut date, mut to, mut price) = (self.date.unwrap_or_default(), self.to.clone(), self.price);
        let mut owner = String::new();
        if let Some(HouseState::Rented(tenancy, plans)) = listing.map(|listing| &listing.state) {
            owner.clone_from(&tenancy.owner);
            match plans {
                HousePlans::Transfer { date: on, to: new_owner, price: agreed, .. } => {
                    (date, to, price) = (*on, new_owner.clone(), *agreed);
                }
                HousePlans::Leave { date: on, .. } => date = *on,
                HousePlans::Stay => {}
            }
        }
        let values: [(&str, Value); 7] = [
            ("house", (*house.name).into()),
            ("limit", interface.number(self.limit as f64).into()),
            ("rent", interface.number(house.rent.into()).into()),
            ("date", clock::in_berlin(date).into()),
            ("to", to.into()),
            ("owner", owner.into()),
            ("price", interface.number(price as f64).into()),
        ];
        interface.translate(&format!("houses.questions.{}", self.deed.name()), &values)
    }

    pub fn shown(&self) -> Value {
        let text = |wrong: Option<&'static str>| wrong.map_or(Value::Nil, Value::from);
        Value::map([
            ("deed", self.deed.name().into()),
            ("is-short", self.deed.is_short().into()),
            ("has-date", self.deed.has_date().into()),
            ("can", self.can_be_sent().into()),
            ("wrong-limit", text(self.wrong.limit)),
            ("wrong-date", text(self.wrong.date)),
            ("wrong-to", self.wrong.to.into()),
            ("wrong-read", self.wrong.read.into()),
        ])
    }
}
