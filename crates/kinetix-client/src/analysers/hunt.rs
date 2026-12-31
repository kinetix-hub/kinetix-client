// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! One hunt: how long it is, what was killed and what was found.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use jiff::Zoned;
use kinetix_assets::Appearances;
use kinetix_protocol::Hunted;

use super::growth::Gained;
use super::prices::Prices;

/// Different names, or things, in one hunt.
const MOST_NAMES: usize = 1000;

#[derive(Default)]
pub struct Hunt {
    /// In milliseconds, and by the clock of the computer, when the first thing of it happened.
    began: Option<(u64, Zoned)>,
    pub killed: BTreeMap<String, u64>,
    pub looted: BTreeMap<String, u64>,
    raw: Gained,
    gained: Gained,
    loot: BTreeMap<u16, u64>,
    supplies: BTreeMap<u16, u64>,
    damage: u64,
    healing: u64,
}

/// The numbers of a hunt that are not of its lists, in the order of the window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Totals {
    pub raw_experience: i64,
    pub experience: i64,
    pub raw_for_an_hour: f64,
    pub for_an_hour: f64,
    pub loot: u64,
    pub supplies: u64,
    pub damage: u64,
    pub healing: u64,
}

impl Totals {
    pub fn balance(&self) -> i64 {
        i64::try_from(self.loot).unwrap_or(i64::MAX).saturating_sub(i64::try_from(self.supplies).unwrap_or(i64::MAX))
    }
}

impl Hunt {
    pub fn hear(&mut self, now: u64, what: &Hunted) {
        match what {
            Hunted::Healed(amount) => self.healing = self.healing.saturating_add((*amount).into()),
            Hunted::Dealt { physical, other, .. } => {
                self.damage = self.damage.saturating_add(u64::from(*physical) + u64::from(*other));
            }
            Hunted::Used(item) => count(&mut self.supplies, item, 1),
            Hunted::Looted { item, name } => {
                let amount = item.amount.max(1).into();
                count(&mut self.loot, &item.id, amount);
                count(&mut self.looted, name, amount);
            }
            Hunted::Killed { name, .. } => count(&mut self.killed, name, 1),
            Hunted::Taken { .. } => return,
        }
        self.begin(now);
    }

    pub fn grow(&mut self, now: u64, raw: i64, total: i64) {
        self.begin(now);
        self.raw.add(now / 1000, raw);
        self.gained.add(now / 1000, total);
    }

    pub fn reach(&mut self, now: u64) {
        self.raw.reach(now / 1000);
        self.gained.reach(now / 1000);
    }

    /// By the prices of now.
    pub fn totals(&self, prices: &Prices, files: &Appearances) -> Totals {
        let worth = |things: &BTreeMap<u16, u64>, price: &dyn Fn(u16) -> u64| {
            things.iter().fold(0_u64, |sum, (item, count)| sum.saturating_add(price(*item).saturating_mul(*count)))
        };
        Totals {
            raw_experience: self.raw.total,
            experience: self.gained.total,
            raw_for_an_hour: self.raw.for_an_hour(),
            for_an_hour: self.gained.for_an_hour(),
            loot: worth(&self.loot, &|item| prices.of_loot(item, files)),
            supplies: worth(&self.supplies, &|item| prices.of_supply(item, files)),
            damage: self.damage,
            healing: self.healing,
        }
    }

    fn begin(&mut self, now: u64) {
        self.began.get_or_insert_with(|| (now, Zoned::now()));
    }

    pub fn seconds(&self, now: u64) -> u64 {
        self.began.as_ref().map_or(0, |(began, _)| now.saturating_sub(*began) / 1000)
    }

    /// How much something that was added up is for an hour.
    // ASSUMED(15.40): by the whole hunt. The official function was not found.
    pub fn for_an_hour(&self, total: u64, now: u64) -> f64 {
        match self.seconds(now) {
            0 => 0.0,
            seconds => total as f64 * 3600.0 / seconds as f64,
        }
    }

    /// The file that the official client writes, which tools of the players read. It is always in English.
    pub fn text(&self, totals: &Totals, now: u64) -> String {
        let mut out = String::new();
        if let Some((_, began)) = &self.began {
            let _ = writeln!(out, "Session data: From {} to {}", moment(began), moment(&Zoned::now()));
        }
        for (name, value) in self.lines(totals, now) {
            let _ = writeln!(out, "{name}: {value}");
        }
        for (name, list) in [("Killed Monsters", &self.killed), ("Looted Items", &self.looted)] {
            let _ = writeln!(out, "{name}:");
            if list.is_empty() {
                let _ = writeln!(out, "  None");
            }
            for (name, count) in list {
                let _ = writeln!(out, "  {count}x {name}");
            }
        }
        out
    }

    /// The same as JSON, with the names and the kinds that the official client gives to them.
    pub fn json(&self, totals: &Totals, now: u64) -> String {
        let mut members = Vec::new();
        if let Some((_, began)) = &self.began {
            members.push(format!("\"Session start\": {}", quoted(&moment(began))));
        }
        members.push(format!("\"Session end\": {}", quoted(&moment(&Zoned::now()))));
        for (name, value) in self.lines(totals, now) {
            let name = if name == "Session" { "Session length" } else { name };
            members.push(format!("{}: {}", quoted(name), quoted(&value)));
        }
        for (name, list) in [("Killed Monsters", &self.killed), ("Looted Items", &self.looted)] {
            let list = list.iter();
            let list = list.map(|(name, count)| format!("{{ \"Count\": {count}, \"Name\": {} }}", quoted(name)));
            let list = list.collect::<Vec<_>>().join(",\n        ");
            let list = if list.is_empty() { "[]".into() } else { format!("[\n        {list}\n    ]") };
            members.push(format!("{}: {list}", quoted(name)));
        }
        format!("{{\n    {}\n}}\n", members.join(",\n    "))
    }

    fn lines(&self, totals: &Totals, now: u64) -> [(&'static str, String); 12] {
        let whole = |number: f64| separated(number.round() as i64);
        let sum = |number: u64| separated(i64::try_from(number).unwrap_or(i64::MAX));
        [
            ("Session", length(self.seconds(now))),
            ("Raw XP Gain", separated(totals.raw_experience)),
            ("XP Gain", separated(totals.experience)),
            ("Raw XP/h", whole(totals.raw_for_an_hour)),
            ("XP/h", whole(totals.for_an_hour)),
            ("Loot", sum(totals.loot)),
            ("Supplies", sum(totals.supplies)),
            ("Balance", separated(totals.balance())),
            ("Damage", sum(totals.damage)),
            ("Damage/h", whole(self.for_an_hour(totals.damage, now))),
            ("Healing", sum(totals.healing)),
            ("Healing/h", whole(self.for_an_hour(totals.healing, now))),
        ]
    }
}

fn count<K, Q>(list: &mut BTreeMap<K, u64>, kind: &Q, amount: u64)
where
    K: Ord + std::borrow::Borrow<Q>,
    Q: Ord + ToOwned<Owned = K> + ?Sized,
{
    if list.len() < MOST_NAMES || list.contains_key(kind) {
        let known = list.entry(kind.to_owned()).or_default();
        *known = known.saturating_add(amount);
    }
}

fn moment(at: &Zoned) -> String {
    at.strftime("%Y-%m-%d, %H:%M:%S").to_string()
}

/// Hours and minutes.
pub fn length(seconds: u64) -> String {
    let minutes = seconds / 60;
    format!("{:02}:{:02}h", minutes / 60, minutes % 60)
}

fn separated(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut out = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if number < 0 { format!("-{out}") } else { out }
}

/// Names come from the server and can have anything.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            letter if letter.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(letter));
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_as_the_official_one() {
        let mut hunt = Hunt::default();
        hunt.begin(1000);
        hunt.begin(9000);
        count(&mut hunt.killed, "rat", 1);
        count(&mut hunt.killed, "rat", 1);
        count(&mut hunt.looted, "gold coin", 70);
        count(&mut hunt.looted, "a \"thing\"\n", 1);
        let totals = Totals { experience: 1234, loot: 70, supplies: 1_000_070, damage: 600, ..Totals::default() };
        let now = 1000 + 1_800_000;
        let text = hunt.text(&totals, now);
        let expected = "Session: 00:30h\nRaw XP Gain: 0\nXP Gain: 1,234\nRaw XP/h: 0\nXP/h: 0\nLoot: 70\n\
                        Supplies: 1,000,070\nBalance: -1,000,000\nDamage: 600\nDamage/h: 1,200\nHealing: 0\n\
                        Healing/h: 0\nKilled Monsters:\n  2x rat\nLooted Items:\n  1x a \"thing\"\n\n  70x gold coin\n";
        assert_eq!(text.split_once('\n').unwrap().1, expected);
        assert!(text.starts_with("Session data: From "));
        let json = hunt.json(&totals, now);
        for part in [
            "\"Session length\": \"00:30h\"",
            "\"Balance\": \"-1,000,000\"",
            "{ \"Count\": 2, \"Name\": \"rat\" }",
            "\"a \\\"thing\\\"\\u000a\"",
        ] {
            assert!(json.contains(part), "{part} in {json}");
        }
        assert!(Hunt::default().json(&totals, now).contains("\"Killed Monsters\": []"));
    }

    #[test]
    fn long_hunts_and_many_names_are_fine() {
        let mut hunt = Hunt::default();
        (0..3000).for_each(|number| count(&mut hunt.killed, &number.to_string(), 1));
        assert!(hunt.killed.len() == MOST_NAMES && hunt.for_an_hour(5, 0) == 0.0);
        assert_eq!([0, 59, 3600, 360_000].map(length), ["00:00h", "00:00h", "01:00h", "100:00h"]);
    }
}
