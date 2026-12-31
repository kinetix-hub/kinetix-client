// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{Friends, Healing, Limit, PotionRow, SpellRow, Support, Watched, When};
use kinetix_ui::Value;

use super::{Given, Rows, choice, limit, spell};

pub const SPELLS: [&str; 3] = ["heal-1", "heal-2", "heal-3"];
pub const POTIONS: [&str; 3] = ["potion-1", "potion-2", "potion-3"];
pub const FRIEND: &str = "friend";
pub const SUPPORT: &str = "support";
/// More names than anyone writes.
const MOST_NAMES: usize = 50;
const MOST_MONSTERS: f64 = 30.0;
/// Nobody was chosen for it yet.
const MONSTERS: u32 = 2;

pub fn first() -> Healing {
    let off = |below| Limit { is_on: false, below };
    let spell = |below| SpellRow { limit: off(below), spell: None };
    let potion = |below, watches| PotionRow { limit: off(below), potion: None, watches };
    Healing {
        spells: [80, 60, 40].map(spell).to_vec(),
        potions: vec![potion(60, Watched::Life), potion(40, Watched::Life), potion(50, Watched::Mana)],
        friends: Friends { row: spell(60), names: None },
        shield: off(30),
        support: Support { row: spell(50), when: When::LifeBelow },
        haste: (false, false),
    }
}

pub fn rows(healing: &Healing) -> Rows {
    let mut rows = Rows::new();
    rows.extend(SPELLS.into_iter().zip(&healing.spells).map(|(name, row)| (name, Value::map(spell(row)))));
    for (name, row) in POTIONS.into_iter().zip(&healing.potions) {
        let watches = if row.watches == Watched::Life { "life" } else { "mana" };
        let row = [limit(row.limit), vec![choice(row.potion), ("watches", watches.into())]].concat();
        rows.push((name, Value::map(row)));
    }
    let names = healing.friends.names.as_ref();
    let who = [
        ("who", if names.is_some() { "names" } else { "party" }.into()),
        ("names", names.map(|names| names.join(", ")).unwrap_or_default().into()),
    ];
    rows.push((FRIEND, Value::map([spell(&healing.friends.row), who.to_vec()].concat())));
    rows.push(("shield", Value::map(limit(healing.shield))));
    let (when, monsters) = match healing.support.when {
        When::LifeBelow => ("life", MONSTERS),
        When::Monsters(least) => ("monsters", least),
    };
    let when = [("when", when.into()), ("monsters", monsters.into())];
    rows.push((SUPPORT, Value::map([spell(&healing.support.row), when.to_vec()].concat())));
    let (is_on, also_safe) = healing.haste;
    rows.push(("haste", Value::map([("on", is_on.into()), ("safe", also_safe.into())])));
    rows
}

pub fn read(given: Given<'_>) -> Healing {
    let first = first();
    let potion = |(row, first): (&str, &PotionRow)| {
        let watches = match given.word(row, "watches").as_str() {
            "life" => Watched::Life,
            "mana" => Watched::Mana,
            _ => first.watches,
        };
        PotionRow { limit: given.limit(row, first.limit), potion: given.choice(row), watches }
    };
    let names = || {
        let names = given.word(FRIEND, "names");
        let names = names.split(',').map(str::trim).filter(|name| !name.is_empty());
        names.take(MOST_NAMES).map(str::to_owned).collect()
    };
    let monsters = || given.number(SUPPORT, "monsters", 1.0, MOST_MONSTERS).map_or(MONSTERS, |least| least as u32);
    let is_by_monsters = given.word(SUPPORT, "when") == "monsters";
    Healing {
        spells: SPELLS.into_iter().zip(&first.spells).map(|(name, first)| given.spell(name, first)).collect(),
        potions: POTIONS.into_iter().zip(&first.potions).map(potion).collect(),
        friends: Friends {
            row: given.spell(FRIEND, &first.friends.row),
            names: (given.word(FRIEND, "who") == "names").then(names),
        },
        shield: given.limit("shield", first.shield),
        support: Support {
            row: given.spell(SUPPORT, &first.support.row),
            when: if is_by_monsters { When::Monsters(monsters()) } else { When::LifeBelow },
        },
        haste: (given.is_on("haste", "on"), given.is_on("haste", "safe")),
    }
}
