// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The creatures to hunt for a prize, and the talisman that helps against them.

use kinetix_assets::Races;
use kinetix_protocol::{Bounties, Bounty, BountyStage, RerollClaim, TalismanGift};
use kinetix_ui::{Interface, Value};

use super::{DIFFICULTIES, amount, difficulties};
use crate::cyclopedia::bestiary::{look, name};

const TIERS: [&str; 4] = ["common", "silver", "gold", "platinum"];
const GIFTS: [&str; 4] = ["damage", "life-leech", "loot", "bestiary"];
const MOST_LEVELS: u16 = 355;
/// Up to this level each one gives more than the ones after it, and then up to the other.
const FIRST_LEVELS: u16 = 15;
const NEXT_LEVELS: u16 = 40;

/// What a level of the talisman gives, in hundredths of a percent, as the official client counts it.
fn power(level: u16, is_bestiary: bool) -> u32 {
    let first = level.min(FIRST_LEVELS);
    let next = (level - first).min(NEXT_LEVELS);
    let last = (level - first - next).min(MOST_LEVELS - FIRST_LEVELS - NEXT_LEVELS);
    let power = 250 + u32::from(first) * 50 + u32::from(next) * 25 + u32::from(last) * 10;
    if is_bestiary { power * 2 } else { power }
}

fn percent(hundredths: u32) -> Value {
    Value::Number(f64::from(hundredths) / 100.0)
}

fn task(task: &Bounty, races: &Races) -> Value {
    let race = races.find(task.race);
    let experience = if task.is_elite { task.elite_experience } else { task.experience };
    let of_elite = |number: u16| if task.is_elite && number > 0 { amount(number.into()) } else { Value::Nil };
    let deed = match task.stage {
        BountyStage::Offered => "select",
        BountyStage::Hunted => "hunted",
        BountyStage::Done => "claim",
    };
    Value::map([
        ("number", u32::from(task.index).into()),
        ("name", name(race, task.race)),
        ("look", look(race, false)),
        ("current", u32::from(task.current).into()),
        ("required", u32::from(task.required).into()),
        ("experience", amount(experience.into())),
        ("points", amount(task.points.into())),
        ("elite-points", of_elite(task.elite_points)),
        ("dust", of_elite(task.dust)),
        ("has-both", (task.is_elite && task.elite_points > 0 && task.dust > 0).into()),
        ("has-one", (task.is_elite && task.elite_points > 0 && task.dust == 0).into()),
        ("tier", TIERS.get(usize::from(task.tier)).copied().unwrap_or("common").into()),
        ("is-elite", task.is_elite.into()),
        ("is-escalated", task.is_escalated.into()),
        ("is-complete", task.is_beast_complete.into()),
        ("deed", deed.into()),
    ])
}

fn gift(number: u32, kind: &str, gift: TalismanGift, interface: &Interface) -> Value {
    let (is_bestiary, is_full) = (kind == "bestiary", gift.level >= MOST_LEVELS);
    let hint = match (is_full, gift.may_rise) {
        (true, _) => interface.translate("task-board.talisman-full", &[]),
        (false, true) => String::new(),
        (false, false) => interface.translate("task-board.no-points", &[]),
    };
    Value::map([
        ("number", number.into()),
        ("kind", kind.into()),
        ("now", percent(power(gift.level, is_bestiary))),
        ("next", percent(power(gift.level.saturating_add(1), is_bestiary))),
        ("price", amount(gift.price.into())),
        ("is-full", is_full.into()),
        ("can-rise", (gift.may_rise && !is_full).into()),
        ("hint", hint.into()),
    ])
}

/// Why no token can be claimed now. Nothing when it can.
fn claim_hint(bounties: &Bounties, interface: &Interface) -> String {
    let why = match bounties.claim {
        RerollClaim::Ready => return String::new(),
        RerollClaim::Claimed => "already-claimed",
        RerollClaim::Full => "limit-reached",
    };
    interface.translate(&format!("task-board.{why}"), &[])
}

pub fn shown(bounties: &Bounties, hardest: u8, races: &Races, interface: &Interface) -> Value {
    let gifts = (0..).zip(GIFTS).zip(bounties.talisman).map(|((number, kind), of)| gift(number, kind, of, interface));
    Value::map([
        ("tasks", Value::List(bounties.tasks.iter().map(|one| task(one, races)).collect())),
        ("difficulty", DIFFICULTIES.get(usize::from(bounties.difficulty)).copied().unwrap_or_default().into()),
        ("difficulties", difficulties(hardest, interface)),
        ("is-elite", bounties.is_elite.into()),
        ("rerolls", amount(bounties.rerolls.into())),
        ("can-reroll", (bounties.rerolls > 0).into()),
        ("is-full", (bounties.rerolls >= bounties.most_rerolls).into()),
        ("can-claim", (bounties.claim == RerollClaim::Ready).into()),
        ("claim-hint", claim_hint(bounties, interface).into()),
        ("talisman", Value::List(gifts.collect())),
    ])
}

#[cfg(test)]
mod tests {
    use super::power;

    #[test]
    fn the_levels_of_the_talisman_give_less_and_less() {
        let all = [0, 1, 15, 16, 55, 56, 355, 400].map(|level| power(level, false));
        assert_eq!(all, [250, 300, 1_000, 1_025, 2_000, 2_010, 5_000, 5_000]);
        assert_eq!(power(1, true), 600);
    }
}
