// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is seen of each spell before it is cast: a small scene around who casts it, over and over.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::AssetError;

/// Much more than the largest of the game has. What is beyond is not read.
const MOST_PREVIEWS: usize = 5000;
const MOST_DEEDS: usize = 500;
const MOST_STEPS: usize = 20;
/// Tiles from who casts it, and milliseconds between two moments.
const FAR: i32 = 20;
const LONGEST: u32 = 60_000;

/// Something that happens at a tile, by how far it is from who casts the spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Effect {
        id: u16,
        at: (i32, i32),
    },
    Missile {
        id: u16,
        at: (i32, i32),
    },
    /// An object that stays there until the end.
    Put {
        id: u16,
        at: (i32, i32),
    },
    Clear {
        id: u16,
        at: (i32, i32),
    },
    /// Who is hit.
    Target {
        at: (i32, i32),
    },
}

impl Deed {
    pub fn at(self) -> (i32, i32) {
        match self {
            Self::Effect { at, .. }
            | Self::Missile { at, .. }
            | Self::Put { at, .. }
            | Self::Clear { at, .. }
            | Self::Target { at } => at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preview {
    /// How many tiles the spell reaches. Zero when it is not told.
    pub range: u8,
    /// What is there from the beginning.
    pub first: Vec<Deed>,
    /// What happens, and how many milliseconds after what came before.
    pub steps: Vec<(u32, Vec<Deed>)>,
}

/// All of them, by the number of the spell.
#[derive(Debug, Default)]
pub struct Previews(HashMap<u16, Preview>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    spellid: u16,
    #[serde(default)]
    range: u8,
    #[serde(default)]
    timestamps: Vec<Moment>,
    #[serde(default)]
    init_actions: Vec<Action>,
}

#[derive(Deserialize)]
struct Moment {
    #[serde(default)]
    timestamp: u32,
    #[serde(default)]
    actions: Vec<Action>,
}

#[derive(Deserialize)]
struct Action {
    action: String,
    x: i32,
    y: i32,
    #[serde(rename = "effectID")]
    effect: Option<u16>,
    #[serde(rename = "missileID")]
    missile: Option<u16>,
    #[serde(rename = "objecttypeID")]
    object: Option<u16>,
}

impl Action {
    /// `None` for what is not known, or is too far to be seen.
    fn deed(&self) -> Option<Deed> {
        let at = (self.x, self.y);
        if at.0.unsigned_abs().max(at.1.unsigned_abs()) > FAR as u32 {
            return None;
        }
        Some(match self.action.as_str() {
            "fieldEffect" => Deed::Effect { id: self.effect?, at },
            "missile" => Deed::Missile { id: self.missile?, at },
            "objecttype" => Deed::Put { id: self.object?, at },
            "clearField" => Deed::Clear { id: self.object?, at },
            "target" => Deed::Target { at },
            _ => return None,
        })
    }
}

fn deeds(actions: &[Action]) -> Vec<Deed> {
    actions.iter().filter_map(Action::deed).take(MOST_DEEDS).collect()
}

impl Previews {
    pub fn open(path: &Path) -> Result<Self, AssetError> {
        let wrong = |reason: String| AssetError::File { path: path.to_owned(), reason };
        let text = std::fs::read_to_string(path).map_err(|error| wrong(error.to_string()))?;
        Self::read(&text).map_err(wrong)
    }

    /// Reads the list as the game has it.
    pub fn read(text: &str) -> Result<Self, String> {
        let entries: HashMap<String, Entry> = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if entries.len() > MOST_PREVIEWS {
            return Err(format!("has {} previews, and the most is {MOST_PREVIEWS}", entries.len()));
        }
        let preview = |entry: Entry| {
            let step = |moment: &Moment| (moment.timestamp.min(LONGEST), deeds(&moment.actions));
            let steps = entry.timestamps.iter().take(MOST_STEPS).map(step).collect();
            (entry.spellid, Preview { range: entry.range, first: deeds(&entry.init_actions), steps })
        };
        Ok(Self(entries.into_values().map(preview).collect()))
    }

    pub fn get(&self, spell: u16) -> Option<&Preview> {
        self.0.get(&spell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_is_seen_of_a_spell() {
        let text = r#"{"7": {"spellid": 7, "range": 4, "name": "x", "initActions": [{"action": "target", "x": 3, "y": 0}],
            "timestamps": [{"timestamp": 0, "actions": [{"action": "missile", "missileID": 5, "x": 3, "y": 0},
                {"action": "dance", "x": 0, "y": 0}, {"action": "fieldEffect", "effectID": 9, "x": 900, "y": 0},
                {"action": "fieldEffect", "x": 1, "y": 0}]},
              {"timestamp": 99999999, "actions": [{"action": "clearField", "objecttypeID": 8, "x": -1, "y": 2}]}]},
            "8": {"spellid": 8}}"#;
        let previews = Previews::read(text).unwrap();
        let steps =
            vec![(0, vec![Deed::Missile { id: 5, at: (3, 0) }]), (LONGEST, vec![Deed::Clear { id: 8, at: (-1, 2) }])];
        let first = vec![Deed::Target { at: (3, 0) }];
        assert_eq!(previews.get(7), Some(&Preview { range: 4, first, steps }));
        assert_eq!(previews.get(8), Some(&Preview::default()));
        assert!(previews.get(9).is_none() && Previews::read("[1]").is_err());
        assert!(Previews::open(Path::new("nowhere/previews.json")).is_err());
    }
}
