// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{AttackRow, Combat, Limit, Prefers, SpellRow};
use kinetix_ui::Value;

use super::{Given, Rows, choice, spell};

pub const ATTACKS: [&str; 6] = ["attack-1", "attack-2", "attack-3", "attack-4", "attack-5", "attack-6"];
pub const STANCE: &str = "stance";
/// How the rows are used, and who is attacked.
const COMBAT: &str = "combat";
pub const PREFERS: [(&str, Prefers); 4] = [
    ("nearest", Prefers::Nearest),
    ("weakest", Prefers::Weakest),
    ("strongest", Prefers::Strongest),
    ("crowded", Prefers::Crowded),
];
/// As many as fit in the widest area.
const MOST_MONSTERS: f64 = 30.0;

pub fn first() -> Combat {
    let row = AttackRow { is_on: false, spell: None, mana: 0, monsters: 1 };
    Combat {
        rows: vec![row; ATTACKS.len()],
        takes_turns: false,
        spares_players: true,
        targets: false,
        prefers: Prefers::Nearest,
        stance: SpellRow { limit: Limit { is_on: false, below: 1 }, spell: None },
    }
}

pub fn rows(combat: &Combat) -> Rows {
    let attack = |row: &AttackRow| {
        let more = [("on", row.is_on.into()), ("mana", u32::from(row.mana).into()), ("monsters", row.monsters.into())];
        Value::map([vec![choice(row.spell)], more.to_vec()].concat())
    };
    let mut rows: Rows = ATTACKS.into_iter().zip(&combat.rows).map(|(name, row)| (name, attack(row))).collect();
    let prefers = PREFERS.iter().find(|(_, prefers)| *prefers == combat.prefers).map_or("", |(name, _)| *name);
    let ways = [
        ("turns", combat.takes_turns.into()),
        ("spares", combat.spares_players.into()),
        ("targets", combat.targets.into()),
        ("prefers", prefers.into()),
    ];
    rows.push((COMBAT, Value::map(ways)));
    rows.push((STANCE, Value::map(spell(&combat.stance))));
    rows
}

pub fn read(given: Given<'_>) -> Combat {
    let first = first();
    let attack = |(row, first): (&str, &AttackRow)| AttackRow {
        is_on: given.is_on(row, "on"),
        spell: given.choice(row),
        mana: given.number(row, "mana", 0.0, 99.0).map_or(first.mana, |mana| mana as u8),
        monsters: given.number(row, "monsters", 1.0, MOST_MONSTERS).map_or(first.monsters, |least| least as u32),
    };
    let prefers = given.word(COMBAT, "prefers");
    Combat {
        rows: ATTACKS.into_iter().zip(&first.rows).map(attack).collect(),
        takes_turns: given.is_on(COMBAT, "turns"),
        // Only when the player says so.
        spares_players: given.of(COMBAT, "spares") != Value::Bool(false),
        targets: given.is_on(COMBAT, "targets"),
        prefers: PREFERS.iter().find(|(name, _)| *name == prefers).map_or(first.prefers, |(_, prefers)| *prefers),
        stance: given.spell(STANCE, &first.stance),
    }
}
