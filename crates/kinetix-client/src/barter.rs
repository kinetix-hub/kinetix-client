// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The trade between two players: the window with what each one gives. The server opens and closes it.

use std::time::Instant;

use kinetix_assets::Appearances;
use kinetix_protocol::{Item, Message, Order};
use kinetix_script::GameCommand;
use kinetix_ui::Value;

use crate::inventory::{Left, described};
use crate::stage::Stage;

const WINDOW: &str = "player-trade";
const DATA: &str = "player-trade";

#[derive(Debug, Clone, PartialEq)]
struct Side {
    name: String,
    items: Vec<Item>,
}

/// The own side and the one of the other player. Who did not answer yet has nothing there.
#[derive(Default)]
pub struct Barter {
    sides: [Option<Side>; 2],
    is_new: bool,
    is_open: bool,
    /// The player agreed, and waits for the other one.
    is_agreed: bool,
}

impl Barter {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::TradeOffer { is_theirs, name, items } => {
                let side = Side { name: name.clone(), items: items.clone() };
                if let Some(own) = self.sides.get_mut(usize::from(*is_theirs)) {
                    *own = Some(side);
                }
                (self.is_new, self.is_agreed) = (true, false);
            }
            Message::TradeClosed => {
                (self.sides, self.is_new) = ([None, None], true);
            }
            _ => {}
        }
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    /// Does what the window asked for. `None` when it is not about this.
    pub fn order_of(&mut self, command: GameCommand) -> Option<Order> {
        let is_trading = self.sides.iter().any(Option::is_some);
        Some(match command {
            GameCommand::AcceptTrade if self.sides.iter().all(Option::is_some) && !self.is_agreed => {
                (self.is_agreed, self.is_new) = (true, true);
                Order::AcceptTrade
            }
            // The server closes the window.
            GameCommand::RejectTrade if is_trading => Order::RejectTrade,
            GameCommand::LookInTrade { is_theirs, place } if is_trading => Order::LookInTrade { is_theirs, place },
            GameCommand::InspectInTrade { is_theirs, place } if is_trading => {
                Order::LookCloserInTrade { is_theirs, place }
            }
            _ => return None,
        })
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, files: &Appearances, stage: &mut Stage) -> Option<Order> {
        // The player closed it, which gives up the trade.
        if self.is_open && !self.is_new && !stage.interface.is_open(WINDOW) {
            self.close(stage);
            return Some(Order::RejectTrade);
        }
        if !std::mem::take(&mut self.is_new) {
            return None;
        }
        if self.sides.iter().all(Option::is_none) {
            self.close(stage);
            return None;
        }
        let [own, theirs] = self.sides.each_ref().map(|side| shown(side.as_ref(), files));
        let state = match (&self.sides, self.is_agreed) {
            ([Some(_), Some(_)], false) => "offered",
            ([Some(_), Some(_)], true) => "agreed",
            _ => "waiting",
        };
        stage.change(DATA, Value::map([("own", own), ("theirs", theirs), ("state", state.into())]));
        if !self.is_open {
            stage.open_window(WINDOW);
            self.is_open = true;
        }
        None
    }
}

fn shown(side: Option<&Side>, files: &Appearances) -> Value {
    let Some(side) = side else { return Value::Nil };
    let now = Instant::now();
    let item = |(place, item): (u32, &Item)| {
        let mut shown = described(&(item.clone(), now), files, now, Left::None);
        if let Value::Map(parts) = &mut shown {
            parts.insert("place".into(), place.into());
        }
        shown
    };
    let items = (1..).zip(&side.items).map(item).collect();
    Value::map([("name", side.name.as_str().into()), ("items", Value::List(items))])
}

#[cfg(test)]
mod tests;
