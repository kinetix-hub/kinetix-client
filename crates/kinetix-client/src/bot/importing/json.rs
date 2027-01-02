// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The routes of the bot of the OTClient of today.

use kinetix_bot::{Deal, Step};
use serde_json::Value;

use super::Brought;
use crate::bot::routes::{WAYS, amount_of, label_of, npc_of, place_of, text_of, wait_of};

const FORMAT: i64 = 1;

/// `None` when it is not one of them.
pub fn read(text: &str) -> Option<Brought> {
    let all: Value = serde_json::from_str(text).ok()?;
    if all.get("format")?.as_i64() != Some(FORMAT) {
        return None;
    }
    let mut brought = Brought::default();
    for kept in all.get("steps")?.as_array()? {
        let kind = kept.get("kind").and_then(Value::as_str).unwrap_or("?");
        brought.add(kind, step(kind, kept));
    }
    Some(brought)
}

fn step(kind: &str, kept: &Value) -> Option<Step> {
    let number = |name: &str| kept.get(name)?.as_i64();
    let word = |name: &str| kept.get(name)?.as_str();
    let at = || place_of(number("x")?, number("y")?, number("z")?);
    let item = || u16::try_from(number("item")?).ok();
    let label = || label_of(word("name")?);
    let talk = |deal: Deal| {
        let npc = npc_of(word("npc")?).filter(|npc| !npc.is_empty() || matches!(deal, Deal::Say(_)))?;
        Some(Step::Talk { at: at()?, npc, deal })
    };
    Some(match kind {
        "walk" => Step::Walk(at()?),
        "stairs" => Step::Stairs(at()?, WAYS.get(usize::try_from(number("dir")?).ok()?)?.1),
        "use" => Step::Use { at: at()?, item: item()? },
        "useWith" => Step::UseWith { at: at()?, item: item().filter(|item| *item > 0)? },
        "label" => Step::Label(label()?),
        "jump" => Step::Jump(label()?),
        "check" => Step::Check(label()?),
        "wait" => Step::Wait(wait_of(number("seconds")?)?),
        "say" => Step::Say(text_of(word("text")?)?),
        "npc" => talk(Deal::Say(text_of(word("text")?)?))?,
        "bank" if number("amount")? == 0 => talk(Deal::Bank)?,
        "bank" => talk(Deal::Withdraw(amount_of(number("amount")?)?))?,
        "buy" => talk(Deal::Buy)?,
        "sell" => talk(Deal::Sell)?,
        "travel" => talk(Deal::Travel(label_of(word("city")?)?))?,
        "deposit" => Step::Keep(at()?),
        _ => return None,
    })
}
