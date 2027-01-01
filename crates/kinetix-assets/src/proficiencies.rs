// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each kind of weapon teaches: some levels, and in each one some perks, of which a character picks one.

use serde::Deserialize;

use crate::{AssetError, Catalog};

/// Much more than there are. A file with more than this is not the one of the game.
const MOST: usize = 10_000;
/// The official window has place for so many levels.
const MOST_LEVELS: usize = 7;
/// The official client has no more than three.
const MOST_PERKS: usize = 8;
/// More than ten times the file of 15.40.
const MOST_BYTES: u64 = 4 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Perk {
    /// The number of what it gives.
    pub kind: u8,
    /// How much of it. A share is told as a fraction.
    pub value: f32,
    /// What it is about, if its kind is about something: a skill, a kind of damage, a spell, a class of creatures or a
    /// distance.
    pub of: u32,
    /// What changes in a spell.
    pub augment: u8,
    /// How often it happens, when it does not always.
    pub chance: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tree {
    pub number: u16,
    /// The perks of each level.
    pub levels: Vec<Vec<Perk>>,
}

/// The trees by their numbers.
#[derive(Debug, Default)]
pub struct Proficiencies(Vec<Tree>);

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TreeEntry {
    proficiency_id: u16,
    levels: Vec<LevelEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LevelEntry {
    perks: Vec<PerkEntry>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct PerkEntry {
    #[serde(rename = "Type")]
    kind: u8,
    value: f32,
    skill_id: Option<u32>,
    damage_type: Option<u32>,
    element_id: Option<u32>,
    spell_id: Option<u32>,
    bestiary_id: Option<u32>,
    range: Option<u32>,
    augment_type: u8,
    multiplier: Option<f32>,
    probability: f32,
}

impl PerkEntry {
    fn perk(&self) -> Perk {
        let abouts = [self.skill_id, self.damage_type, self.element_id, self.spell_id, self.bestiary_id, self.range];
        Perk {
            kind: self.kind,
            value: self.multiplier.unwrap_or(self.value),
            of: abouts.into_iter().flatten().next().unwrap_or_default(),
            augment: self.augment_type,
            chance: self.probability,
        }
    }
}

impl Proficiencies {
    /// Without the file there is none, and nothing else changes.
    pub fn open(catalog: &Catalog) -> Result<Self, AssetError> {
        let Some(path) = catalog.proficiencies() else { return Ok(Self::default()) };
        let read = || {
            let size = std::fs::metadata(&path).map_err(|error| error.to_string())?.len();
            if size > MOST_BYTES {
                return Err("it is too large".to_owned());
            }
            Self::read(&std::fs::read(&path).map_err(|error| error.to_string())?)
        };
        read().map_err(|reason| AssetError::File { path: path.clone(), reason })
    }

    pub fn read(text: &[u8]) -> Result<Self, String> {
        let entries: Vec<TreeEntry> = serde_json::from_slice(text).map_err(|error| error.to_string())?;
        if entries.len() > MOST {
            return Err("it has too many weapons".into());
        }
        let mut all = Vec::with_capacity(entries.len());
        for entry in entries {
            let has_place = entry.levels.iter().all(|level| (1..=MOST_PERKS).contains(&level.perks.len()));
            if !has_place || !(1..=MOST_LEVELS).contains(&entry.levels.len()) {
                return Err(format!("weapon {} has a wrong number of levels or of perks", entry.proficiency_id));
            }
            let perks = |level: &LevelEntry| level.perks.iter().map(PerkEntry::perk).collect();
            all.push(Tree { number: entry.proficiency_id, levels: entry.levels.iter().map(perks).collect() });
        }
        all.sort_by_key(|tree: &Tree| tree.number);
        all.dedup_by_key(|tree| tree.number);
        Ok(Self(all))
    }

    pub fn find(&self, number: u16) -> Option<&Tree> {
        let place = self.0.binary_search_by_key(&number, |tree| tree.number).ok()?;
        self.0.get(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_has_its_levels_and_perks() {
        let text = r#"[
            {"ProficiencyId": 9, "Name": "B", "Version": 2, "Levels": [{"Perks": [{"Type": 0, "Value": 1}]}]},
            {"ProficiencyId": 4, "Name": "A", "Levels": [
                {"Perks": [{"Type": 3, "SkillId": 8, "Value": 1}, {"Type": 22, "Range": 3, "Value": 10}]},
                {"Perks": [{"Type": 5, "AugmentType": 6, "SpellId": 105, "Value": -6.0}]},
                {"Perks": [{"Type": 32, "ElementId": 16, "MissileId": 7, "Multiplier": 2.0, "Probability": 0.01}]}]}]"#;
        let all = Proficiencies::read(text.as_bytes()).unwrap();
        let perk = |kind, of, value| Perk { kind, of, value, ..Perk::default() };
        let expected = vec![
            vec![perk(3, 8, 1.0), perk(22, 3, 10.0)],
            vec![Perk { augment: 6, ..perk(5, 105, -6.0) }],
            vec![Perk { chance: 0.01, ..perk(32, 16, 2.0) }],
        ];
        assert_eq!(all.find(4), Some(&Tree { number: 4, levels: expected }));
        assert!(all.find(9).is_some() && all.find(5).is_none());
        for end in 0..text.len() {
            assert!(Proficiencies::read(&text.as_bytes()[..end]).is_err());
        }
    }

    #[test]
    fn trees_that_do_not_fit_are_refused() {
        let level = r#"{"Perks": [{"Type": 0, "Value": 1}]}"#;
        let tree = |levels: &[&str]| format!(r#"[{{"ProficiencyId": 1, "Levels": [{}]}}]"#, levels.join(","));
        assert!(Proficiencies::read(tree(&[level; 7]).as_bytes()).is_ok());
        assert!(Proficiencies::read(tree(&[level; 8]).as_bytes()).is_err());
        assert!(Proficiencies::read(tree(&[]).as_bytes()).is_err());
        assert!(Proficiencies::read(tree(&[r#"{"Perks": []}"#]).as_bytes()).is_err());
    }
}
