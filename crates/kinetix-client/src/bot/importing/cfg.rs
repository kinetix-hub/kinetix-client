// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The routes of the older bot of the OTClient: in each line, what is done and with what.

use kinetix_bot::{Deal, LONGEST_LABEL, LONGEST_WAIT, Step};
use kinetix_core::Position;

use super::{Brought, mark_stairs};
use crate::bot::routes::{amount_of, label_of, npc_of, place_of, text_of};

/// Of the bot itself, and nothing of the way.
const IGNORED: [&str; 2] = ["config", "extensions"];

/// The kind and the value of each line. One in `[[ ]]` may have many lines, of which only the first one is given.
fn lines(text: &str) -> Vec<(String, &str)> {
    let (mut found, mut is_inside) = (Vec::new(), false);
    for line in text.lines().map(str::trim) {
        if is_inside {
            is_inside = !line.ends_with("]]");
            continue;
        }
        let Some((kind, value)) = line.split_once(':') else { continue };
        let (kind, value) = (kind.trim(), value.trim());
        if !kind.is_empty() && kind.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_') {
            found.push((kind.to_lowercase(), value));
            is_inside = value.starts_with("[[") && !value.contains("]]");
        }
    }
    found
}

pub fn read(text: &str) -> Brought {
    let mut brought = Brought::default();
    let mut last = None;
    for (kind, value) in lines(text) {
        if IGNORED.contains(&kind.as_str()) {
            continue;
        }
        let step = step(&kind, value, last);
        last = step.as_ref().and_then(Step::place).or(last);
        brought.add(&kind, step);
    }
    mark_stairs(&mut brought);
    brought
}

/// `last` is the last place of the route, for what has none.
fn step(kind: &str, value: &str, last: Option<Position>) -> Option<Step> {
    let parts: Vec<_> = value.split(',').map(str::trim).collect();
    let word = |place: usize| parts.get(place).copied();
    let number = |place: usize| word(place)?.parse::<i64>().ok();
    let place = |first: usize| place_of(number(first)?, number(first + 1)?, number(first + 2)?);
    let label = |text: &str| label_of(&text.trim().chars().take(LONGEST_LABEL).collect::<String>());
    let npc = |place: usize| word(place).and_then(npc_of).filter(|npc| !npc.is_empty());
    let talk = |npc: String, deal: Deal| Some(Step::Talk { at: last?, npc, deal });
    Some(match kind {
        "goto" => Step::Walk(place(0)?),
        "use" => Step::Use { at: place(0)?, item: 0 },
        "usewith" => Step::UseWith { at: place(1)?, item: u16::try_from(number(0)?).ok().filter(|item| *item > 0)? },
        "label" => Step::Label(label(value)?),
        "gotolabel" => Step::Jump(label(value)?),
        "supplycheck" => Step::Check(label(word(0)?)?),
        "delay" => {
            // In milliseconds there.
            let seconds = (number(0)?.max(0) as u64).div_ceil(1_000).clamp(1, LONGEST_WAIT.into());
            Step::Wait(u16::try_from(seconds).ok()?)
        }
        "say" => Step::Say(text_of(value)?),
        "npcsay" => talk(String::new(), Deal::Say(text_of(value)?))?,
        "buysupplies" => talk(npc(0)?, Deal::Buy)?,
        "sellall" => talk(npc(0)?, Deal::Sell)?,
        "travel" => talk(npc(0)?, Deal::Travel(label_of(word(1)?)?))?,
        "depositor" => Step::Keep(last?),
        "bank" => match word(0)?.to_lowercase().as_str() {
            "deposit" => talk(npc(1)?, Deal::Bank)?,
            "withdraw" => talk(npc(1)?, Deal::Withdraw(amount_of(number(2)?)?))?,
            _ => return None,
        },
        _ => return None,
    })
}
