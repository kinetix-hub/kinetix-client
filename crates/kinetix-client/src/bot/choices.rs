// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player chose for the bot: how it begins, as the windows change it and as it is kept.

use kinetix_bot::{Friends, Healing, Limit, PotionRow, SpellRow, Support, Watched, When};
use kinetix_ui::Value;
use toml::Value as Kind;

/// Changes when what is kept would be read as something else.
const FORMAT: i64 = 1;
pub const SPELLS: [&str; 3] = ["heal-1", "heal-2", "heal-3"];
pub const POTIONS: [&str; 3] = ["potion-1", "potion-2", "potion-3"];
pub const FRIEND: &str = "friend";
pub const SUPPORT: &str = "support";
/// More names than anyone writes.
const MOST_NAMES: usize = 50;
const MOST_MONSTERS: f64 = 30.0;
/// Nobody was chosen for it yet.
const MONSTERS: u32 = 2;

/// As it begins, with everything off.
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

pub fn has_agreed(kept: Option<&Kind>) -> bool {
    kept.and_then(|kept| kept.get("agreed")?.as_bool()).unwrap_or(false)
}

/// What was kept, or the beginning when it is of a format that is not known here.
pub fn open(kept: Option<Kind>) -> Healing {
    let is_known = |kept: &Kind| kept.get("format").and_then(Kind::as_integer) == Some(FORMAT);
    kept.filter(is_known).map_or_else(first, |kept| read(&kept.into()))
}

pub fn kept(healing: &Healing, has_agreed: bool) -> Kind {
    let mut kept = toml::Table::new();
    kept.insert("format".into(), FORMAT.into());
    kept.insert("agreed".into(), has_agreed.into());
    if let Value::Map(rows) = value(healing) {
        kept.extend(rows.into_iter().map(|(name, row)| (name, written(row))));
    }
    Kind::Table(kept)
}

fn written(value: Value) -> Kind {
    match value {
        Value::Bool(value) => value.into(),
        Value::Number(number) => (number as i64).into(),
        Value::Text(text) => text.into(),
        Value::Map(map) => Kind::Table(map.into_iter().map(|(name, value)| (name, written(value))).collect()),
        // There is none of these here.
        Value::Nil | Value::List(_) => Kind::Boolean(false),
    }
}

/// As the windows have it.
pub fn value(healing: &Healing) -> Value {
    let limit = |limit: Limit| vec![("on", limit.is_on.into()), ("below", u32::from(limit.below).into())];
    // Zero for none, so that what was chosen can also be taken away.
    let choice = |id: Option<u16>| ("choice", u32::from(id.unwrap_or_default()).into());
    let spell = |row: &SpellRow| [limit(row.limit), vec![choice(row.spell)]].concat();
    let mut rows: Vec<(&str, Value)> = Vec::new();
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
    Value::map(rows)
}

/// Anything can be there: the file is of the player, and a field is empty while it is written. What is not understood
/// is as in the beginning.
pub fn read(value: &Value) -> Healing {
    let first = first();
    let of = |row: &str, name: &str| match value {
        Value::Map(rows) => match rows.get(row) {
            Some(Value::Map(row)) => row.get(name).cloned().unwrap_or_default(),
            _ => Value::Nil,
        },
        _ => Value::Nil,
    };
    let is_on = |row: &str, name: &str| of(row, name) == Value::Bool(true);
    let number = |row: &str, name: &str, least: f64, most: f64| {
        let number = match of(row, name) {
            Value::Text(text) => text.trim().parse().ok(),
            other => other.number(),
        };
        number.filter(|number: &f64| number.is_finite()).map(|number| number.clamp(least, most))
    };
    let limit = |row: &str, first: Limit| Limit {
        is_on: is_on(row, "on"),
        below: number(row, "below", 1.0, 99.0).map_or(first.below, |below| below as u8),
    };
    let choice = |row: &str| number(row, "choice", 0.0, u16::MAX.into()).map(|id| id as u16).filter(|id| *id > 0);
    let spell = |row: &str, first: &SpellRow| SpellRow { limit: limit(row, first.limit), spell: choice(row) };
    let word = |row: &str, name: &str| match of(row, name) {
        Value::Text(text) => text,
        _ => String::new(),
    };
    let potion = |(row, first): (&str, &PotionRow)| {
        let watches = match word(row, "watches").as_str() {
            "life" => Watched::Life,
            "mana" => Watched::Mana,
            _ => first.watches,
        };
        PotionRow { limit: limit(row, first.limit), potion: choice(row), watches }
    };
    let names = || {
        let names = word(FRIEND, "names");
        let names = names.split(',').map(str::trim).filter(|name| !name.is_empty());
        names.take(MOST_NAMES).map(str::to_owned).collect()
    };
    let monsters = || number(SUPPORT, "monsters", 1.0, MOST_MONSTERS).map_or(MONSTERS, |least| least as u32);
    Healing {
        spells: SPELLS.into_iter().zip(&first.spells).map(|(name, first)| spell(name, first)).collect(),
        potions: POTIONS.into_iter().zip(&first.potions).map(potion).collect(),
        friends: Friends {
            row: spell(FRIEND, &first.friends.row),
            names: (word(FRIEND, "who") == "names").then(names),
        },
        shield: limit("shield", first.shield),
        support: Support {
            row: spell(SUPPORT, &first.support.row),
            when: if word(SUPPORT, "when") == "monsters" { When::Monsters(monsters()) } else { When::LifeBelow },
        },
        haste: (is_on("haste", "on"), is_on("haste", "safe")),
    }
}
