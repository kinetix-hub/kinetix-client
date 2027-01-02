// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The routes of the hunts: one file for each, the same ones for all the characters.

use std::path::PathBuf;

use kinetix_bot::{Deal, LONGEST_LABEL, LONGEST_TEXT, LONGEST_WAIT, MOST_STEPS, Step};
use kinetix_core::{FLOORS, Position, Way};
use toml::{Table, Value as Kind};

use crate::settings::{Kept, file_named};

const FOLDER: &str = "routes";
/// Changes when a route would be read as something else.
const FORMAT: i64 = 1;
/// In letters.
const LONGEST_NAME: usize = 40;
/// Of an NPC.
const LONGEST_NPC: usize = 60;
/// Taken from the bank at once.
const MOST_MONEY: u32 = 1_000_000_000;
/// Files looked at to find them, and how many are shown.
const MOST_FILES: usize = 500;
const MOST: usize = 100;
pub const WAYS: [(&str, Way); 8] = [
    ("north", Way::North),
    ("east", Way::East),
    ("south", Way::South),
    ("west", Way::West),
    ("north-east", Way::NorthEast),
    ("south-east", Way::SouthEast),
    ("south-west", Way::SouthWest),
    ("north-west", Way::NorthWest),
];

/// Why a name cannot be used, as the name of its text.
pub fn name_problem(name: &str, others: &[String]) -> Option<&'static str> {
    if name.is_empty() {
        Some("no-name")
    } else if name.chars().count() > LONGEST_NAME || file_of(name).is_none() {
        Some("long-name")
    } else if others.iter().any(|other| file_of(other) == file_of(name)) {
        Some("taken-name")
    } else if others.len() >= MOST {
        Some("many-routes")
    } else {
        None
    }
}

pub fn label_of(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= LONGEST_LABEL).then(|| text.to_owned())
}

/// What is said to an NPC or in the open.
pub fn text_of(text: &str) -> Option<String> {
    let text = text.trim();
    let is_plain = !text.chars().any(char::is_control);
    (!text.is_empty() && is_plain && text.chars().count() <= LONGEST_TEXT).then(|| text.to_owned())
}

pub fn amount_of(amount: i64) -> Option<u32> {
    u32::try_from(amount).ok().filter(|amount| (1..=MOST_MONEY).contains(amount))
}

pub fn npc_of(name: &str) -> Option<String> {
    let name = name.trim();
    (name.chars().count() <= LONGEST_NPC).then(|| name.to_owned())
}

pub fn place_of(x: i64, y: i64, z: i64) -> Option<Position> {
    let side = |side: i64| u16::try_from(side).ok().filter(|side| (1..u16::MAX).contains(side));
    let z = u8::try_from(z).ok().filter(|z| *z < FLOORS)?;
    Some(Position { x: side(x)?, y: side(y)?, z })
}

pub fn wait_of(seconds: i64) -> Option<u16> {
    u16::try_from(seconds).ok().filter(|seconds| (1..=LONGEST_WAIT).contains(seconds))
}

fn file_of(name: &str) -> Option<PathBuf> {
    file_named("route", name).map(|file| PathBuf::from(FOLDER).join(file))
}

fn kept_as(name: &str, shared: Option<&Kept>) -> Option<Kept> {
    shared?.beside(&file_of(name)?)
}

/// The names of all of them.
pub fn names(shared: Option<&Kept>) -> Vec<String> {
    let folder = shared.and_then(Kept::folder);
    let files = folder.and_then(|folder| std::fs::read_dir(folder.join(FOLDER)).ok());
    let mut names = Vec::new();
    for file in files.into_iter().flatten().flatten().take(MOST_FILES) {
        let place = PathBuf::from(FOLDER).join(file.file_name());
        let kept = shared.and_then(|shared| shared.beside(&place));
        let name = kept.and_then(|kept| kept.read("name")?.as_str().map(str::to_owned));
        // The name has to be the one of this file, which anyone can change.
        names.extend(name.filter(|name| file_of(name) == Some(place)));
    }
    names.sort_by_key(|name| name.to_lowercase());
    names.truncate(MOST);
    names
}

/// `None` when it is not there or something of it is wrong. With one bad step nothing of it is used: walking it with a
/// hole could take the character to another place.
pub fn read(name: &str, shared: Option<&Kept>) -> Option<Vec<Step>> {
    let all = kept_as(name, shared)?.all()?;
    if all.get("format").and_then(Kind::as_integer) != Some(FORMAT) {
        return None;
    }
    let steps = all.get("steps").map_or(Some(&[][..]), |steps| steps.as_array().map(Vec::as_slice))?;
    (steps.len() <= MOST_STEPS).then(|| steps.iter().map(step).collect())?
}

pub fn write(name: &str, steps: &[Step], shared: Option<&Kept>) {
    let Some(kept) = kept_as(name, shared) else { return };
    let mut all = Table::new();
    all.insert("format".into(), FORMAT.into());
    all.insert("name".into(), name.into());
    all.insert("steps".into(), Kind::Array(steps.iter().map(written).collect()));
    if let Err(error) = kept.write(&all) {
        eprintln!("the route could not be saved: {error:#}");
    }
}

pub fn forget(name: &str, shared: Option<&Kept>) {
    if let Some(Err(error)) = kept_as(name, shared).map(|kept| kept.forget()) {
        eprintln!("the route could not be taken away: {error:#}");
    }
}

/// The name of the kind of a step, and of its text.
pub fn kind_of(step: &Step) -> &'static str {
    match step {
        Step::Walk(_) => "walk",
        Step::Stairs(..) => "stairs",
        Step::Use { .. } => "use",
        Step::UseWith { .. } => "use-with",
        Step::Label(_) => "label",
        Step::Jump(_) => "jump",
        Step::Wait(_) => "wait",
        Step::Check(_) => "check",
        Step::Keep(_) => "keep",
        Step::Say(_) => "say",
        Step::Talk { deal, .. } => match deal {
            Deal::Bank => "bank",
            Deal::Sell => "sell",
            Deal::Buy => "buy",
            Deal::Travel(_) => "travel",
            Deal::Withdraw(_) => "withdraw",
            Deal::Say(_) => "talk",
        },
    }
}

fn step(kept: &Kind) -> Option<Step> {
    let number = |name: &str| kept.get(name)?.as_integer();
    let word = |name: &str| kept.get(name)?.as_str();
    let at = || place_of(number("x")?, number("y")?, number("z")?);
    let item = || u16::try_from(number("item")?).ok();
    let talk = |deal: Deal| {
        // Any of them hears words, and only who has a name does the rest.
        let npc = npc_of(word("npc")?).filter(|npc| !npc.is_empty() || matches!(deal, Deal::Say(_)))?;
        Some(Step::Talk { at: at()?, npc, deal })
    };
    Some(match word("kind")? {
        "walk" => Step::Walk(at()?),
        "stairs" => Step::Stairs(at()?, WAYS.iter().find(|(name, _)| Some(*name) == word("way")).map(|(_, way)| *way)?),
        "use" => Step::Use { at: at()?, item: item()? },
        "use-with" => Step::UseWith { at: at()?, item: item().filter(|item| *item > 0)? },
        "label" => Step::Label(label_of(word("name")?)?),
        "jump" => Step::Jump(label_of(word("name")?)?),
        "wait" => Step::Wait(wait_of(number("seconds")?)?),
        "check" => Step::Check(label_of(word("name")?)?),
        "keep" => Step::Keep(at()?),
        "bank" => talk(Deal::Bank)?,
        "sell" => talk(Deal::Sell)?,
        "buy" => talk(Deal::Buy)?,
        "say" => Step::Say(text_of(word("text")?)?),
        "talk" => talk(Deal::Say(text_of(word("text")?)?))?,
        "withdraw" => talk(Deal::Withdraw(amount_of(number("amount")?)?))?,
        "travel" => talk(Deal::Travel(label_of(word("name")?)?))?,
        _ => return None,
    })
}

fn written(step: &Step) -> Kind {
    let mut kept = Table::new();
    let mut keep = |name: &str, value: Kind| kept.insert(name.into(), value);
    keep("kind", kind_of(step).into());
    if let Some(at) = step.place() {
        keep("x", i64::from(at.x).into());
        keep("y", i64::from(at.y).into());
        keep("z", i64::from(at.z).into());
    }
    match step {
        Step::Walk(_) | Step::Keep(_) => {}
        Step::Talk { npc, deal, .. } => {
            keep("npc", npc.as_str().into());
            match deal {
                Deal::Travel(place) => drop(keep("name", place.as_str().into())),
                Deal::Say(text) => drop(keep("text", text.as_str().into())),
                Deal::Withdraw(amount) => drop(keep("amount", i64::from(*amount).into())),
                Deal::Bank | Deal::Sell | Deal::Buy => {}
            }
        }
        Step::Stairs(_, way) => {
            keep("way", name_of(*way).into());
        }
        Step::Use { item, .. } | Step::UseWith { item, .. } => {
            keep("item", i64::from(*item).into());
        }
        Step::Label(name) | Step::Jump(name) | Step::Check(name) => {
            keep("name", name.as_str().into());
        }
        Step::Say(text) => {
            keep("text", text.as_str().into());
        }
        Step::Wait(seconds) => {
            keep("seconds", i64::from(*seconds).into());
        }
    }
    Kind::Table(kept)
}

pub fn name_of(way: Way) -> &'static str {
    WAYS.iter().find(|(_, other)| *other == way).map_or("", |(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Position = Position { x: 32_368, y: 32_215, z: 7 };

    #[test]
    fn a_route_is_read_as_it_was_written() {
        let folder = std::env::temp_dir().join(format!("kinetix-routes-{}", std::process::id()));
        let shared = Kept::open(Some(folder.clone()));
        let shared = Some(&shared);
        let ways = WAYS.map(|(_, way)| Step::Stairs(AT, way));
        let more = [
            Step::Walk(AT),
            Step::Use { at: AT, item: 1948 },
            Step::UseWith { at: AT, item: 3003 },
            Step::Label("caça".into()),
            Step::Wait(600),
            Step::Jump("caça".into()),
            Step::Check("caça".into()),
            Step::Keep(AT),
            Step::Say("utevo lux".into()),
            Step::Use { at: AT, item: 0 },
            Step::Talk { at: AT, npc: String::new(), deal: Deal::Say("mission, yes".into()) },
        ];
        let talk = |deal| Step::Talk { at: AT, npc: "Captain Bluebear".into(), deal };
        let talks =
            [Deal::Bank, Deal::Sell, Deal::Buy, Deal::Travel("ab'dendriel".into()), Deal::Withdraw(500)].map(talk);
        let steps = [&ways[..], &more[..], &talks[..]].concat();
        write("Ratos de Thais", &steps, shared);
        write("a/../b", &[], shared);
        let all = (names(shared), read("Ratos de Thais", shared), read("a/../b", shared), read("other", shared));
        let outside = folder.join("b.toml").exists();
        // What is not a route, or was put under another name, is not one of them.
        let place = |name: &str| folder.join(FOLDER).join(name);
        std::fs::copy(place("route-ratos_de_thais.toml"), place("route-x.toml")).unwrap();
        std::fs::write(place("y.toml"), "name = 5").unwrap();
        let after = names(shared);
        forget("Ratos de Thais", shared);
        let left = names(shared);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(all.0, ["a/../b", "Ratos de Thais"]);
        assert_eq!((all.1, all.2, all.3, outside), (Some(steps), Some(vec![]), None, false));
        assert_eq!((after, left), (all.0, vec!["a/../b".to_owned()]));
    }

    #[test]
    fn a_step_that_is_wrong_is_not_read() {
        let read = |text: &str| step(&Kind::Table(text.parse().unwrap()));
        assert!(read("kind = 'walk'\nx = 5\ny = 5\nz = 15").is_some());
        for wrong in [
            "kind = 'walk'\nx = 5\ny = 5\nz = 16",
            "kind = 'walk'\nx = 5\ny = -5\nz = 7",
            "kind = 'walk'\nx = 65535\ny = 5\nz = 7",
            "kind = 'walk'\nx = '5'\ny = 5\nz = 7",
            "kind = 'fly'\nx = 5\ny = 5\nz = 7",
            "kind = 'stairs'\nx = 5\ny = 5\nz = 7\nway = 'up'",
            "kind = 'use-with'\nx = 5\ny = 5\nz = 7\nitem = 0",
            "kind = 'say'\ntext = \"a\\nb\"",
            "kind = 'withdraw'\nx = 5\ny = 5\nz = 7\nnpc = 'Ana'\namount = 0",
            "kind = 'label'\nname = ' '",
            "kind = 'jump'\nname = 'a name that has too many letters'",
            "kind = 'wait'\nseconds = 601",
            "kind = 'bank'\nx = 5\ny = 5\nz = 7",
            "kind = 'travel'\nx = 5\ny = 5\nz = 7\nnpc = 'Ana'",
            "x = 5",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_name_is_new_and_fits() {
        let others = ["Rats".to_owned()];
        let problem = |name: &str| name_problem(name, &others);
        assert_eq!((problem("Wolves"), problem(""), problem("rats")), (None, Some("no-name"), Some("taken-name")));
        assert_eq!(problem(&"a".repeat(41)), Some("long-name"));
        assert_eq!(name_problem("a", &vec!["b".to_owned(); MOST]), Some("many-routes"));
    }
}
