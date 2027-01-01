// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player is asked before something in the task board cannot be taken back.

use kinetix_assets::Appearances;
use kinetix_protocol::{TaskOffer, TaskRequest, WeeklyTasks};
use kinetix_ui::Value;

use super::{amount, shop, week};
use crate::game::Game;
use crate::stage::Stage;

pub const WINDOW: &str = "task-question";
pub const PURCHASE: &str = "task-purchase";

/// What is done when the player agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub window: &'static str,
    pub request: TaskRequest,
}

fn open(about: &str, text: String, can_be_done: bool, stage: &mut Stage) {
    let question = [("about", about.into()), ("text", text.into()), ("can-be-done", can_be_done.into())];
    stage.change(WINDOW, Value::map(question));
    stage.open_window(WINDOW);
}

/// Only says why the window does not open.
pub fn tell(why: &str, stage: &mut Stage) {
    let text = stage.interface.translate(&format!("task-board.questions.{why}"), &[]);
    open(why, text, false, stage);
}

/// What is being hunted would be lost.
pub fn reroll(stage: &mut Stage) -> Asked {
    let text = stage.interface.translate("task-board.questions.reroll", &[]);
    open("reroll", text, true, stage);
    Asked { window: WINDOW, request: TaskRequest::Reroll }
}

pub fn deliver(tasks: &WeeklyTasks, index: u8, files: &Appearances, stage: &mut Stage) -> Option<Asked> {
    let one = tasks.deliveries.iter().find(|one| one.index == index && !one.is_done)?;
    let values = [("amount", amount(one.required.into())), ("name", week::name_of(one.item, files).into())];
    let text = stage.interface.translate("task-board.questions.deliver", &values);
    open("deliver", text, true, stage);
    Some(Asked { window: WINDOW, request: TaskRequest::Deliver(index) })
}

pub fn buy(offer: &TaskOffer, index: u16, game: &Game, stage: &mut Stage) -> Asked {
    let own = game.own().and_then(|own| game.state.creatures().get(own)).map(|own| own.outfit);
    let is_elite = shop::is_for_elite(&offer.ware);
    let name = [("name", shop::title(offer, &stage.interface).into())];
    let text = stage.interface.translate("task-board.questions.buy", &name);
    let question = [
        ("words", Value::List(text.split_whitespace().map(Value::from).collect())),
        ("price", stage.interface.number(f64::from(offer.price)).into()),
        ("coin", if is_elite { "elite-bounty-points" } else { "hunting-task-points" }.into()),
        ("picture", shop::picture(&offer.ware, own.as_ref())),
    ];
    stage.change(PURCHASE, Value::map(question));
    stage.open_window(PURCHASE);
    Asked { window: PURCHASE, request: TaskRequest::Buy(index) }
}
