// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player is asked before gold or wildcards are spent on a prey.

use kinetix_protocol::{PreyRenewal, PreyRequest};
use kinetix_ui::Value;

use super::{Money, amount};
use crate::stage::Stage;

pub const WINDOW: &str = "prey-question";

/// What is done when the player agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub slot: u8,
    pub request: PreyRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    FreeList,
    List,
    NoGold,
    Cards,
    /// None would be left.
    LastCards,
    NoCards,
    Renewal,
}

impl About {
    pub fn can_be_done(self) -> bool {
        !matches!(self, Self::NoGold | Self::NoCards)
    }

    fn name(self) -> &'static str {
        match self {
            Self::FreeList => "free-list",
            Self::List => "list",
            Self::NoGold => "no-gold",
            Self::Cards => "cards",
            Self::LastCards => "last-cards",
            Self::NoCards => "no-cards",
            Self::Renewal => "renewal",
        }
    }
}

fn cards(request: PreyRequest, money: Money) -> u8 {
    match request {
        PreyRequest::Any | PreyRequest::Renew(PreyRenewal::Lock) => money.any,
        _ => money.bonus,
    }
}

/// `None` when nothing is asked.
pub fn about(request: PreyRequest, is_free: bool, money: Money) -> Option<About> {
    Some(match request {
        PreyRequest::List if is_free => About::FreeList,
        PreyRequest::List if money.has_list() => About::List,
        PreyRequest::List => About::NoGold,
        PreyRequest::Bonus | PreyRequest::Any => match money.cards.cmp(&cards(request, money).into()) {
            std::cmp::Ordering::Less => About::NoCards,
            std::cmp::Ordering::Equal => About::LastCards,
            std::cmp::Ordering::Greater => About::Cards,
        },
        PreyRequest::Renew(PreyRenewal::Bonus | PreyRenewal::Lock) => About::Renewal,
        PreyRequest::Renew(PreyRenewal::None) | PreyRequest::Choose(_) | PreyRequest::ChooseAny(_) => return None,
    })
}

pub fn open(about: About, request: PreyRequest, money: Money, stage: &mut Stage) {
    let (price, has) = match request {
        PreyRequest::List => (money.list.into(), money.gold),
        _ => (cards(request, money).into(), money.cards),
    };
    let what = if request == PreyRequest::Renew(PreyRenewal::Lock) { "lock" } else { "auto-bonus" };
    let question = Value::map([
        ("about", about.name().into()),
        ("caption", if request == PreyRequest::List { "list" } else { "cards" }.into()),
        ("can-be-done", about.can_be_done().into()),
        ("what", what.into()),
        ("price", amount(price)),
        ("has", amount(has)),
    ]);
    stage.change(WINDOW, question);
    stage.open_window(WINDOW);
}

/// Only says why the window does not open.
pub fn tell(why: &str, stage: &mut Stage) {
    let zero = || amount(0);
    let told = [("about", why.into()), ("caption", why.into()), ("can-be-done", false.into()), ("what", "lock".into())];
    stage.change(WINDOW, Value::map(told.into_iter().chain([("price", zero()), ("has", zero())])));
    stage.open_window(WINDOW);
}
