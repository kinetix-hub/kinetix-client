// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::AssetError;

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    file: String,
    #[serde(default, rename = "spritetype")]
    shape: u8,
    #[serde(default, rename = "firstspriteid")]
    first: u32,
    #[serde(default, rename = "lastspriteid")]
    last: u32,
}

/// A file with many sprites of the same size.
#[derive(Debug, Clone)]
pub(crate) struct SheetFile {
    pub file: Box<str>,
    pub first: u32,
    pub last: u32,
    /// Width and height of each sprite.
    pub size: (u32, u32),
}

/// The list of files of the game, from `catalog-content.json`.
#[derive(Debug)]
pub struct Catalog {
    pub(crate) folder: PathBuf,
    appearances: Box<str>,
    races: Option<Box<str>>,
    world: Option<Box<str>>,
    chart: Option<Box<str>>,
    blueprints: Option<Box<str>>,
    proficiencies: Option<Box<str>>,
    sheets: Vec<SheetFile>,
}

impl Catalog {
    pub fn open(folder: &Path) -> Result<Self, AssetError> {
        let path = folder.join("catalog-content.json");
        let failed = |reason: String| AssetError::File { path: path.clone(), reason };
        let text = std::fs::read(&path).map_err(|error| failed(error.to_string()))?;
        Self::read(folder, &text).map_err(failed)
    }

    fn read(folder: &Path, text: &[u8]) -> Result<Self, String> {
        let entries: Vec<Entry> = serde_json::from_slice(text).map_err(|error| error.to_string())?;
        let (mut appearances, mut races, mut world, mut chart) = (None, None, None, None);
        let (mut blueprints, mut proficiencies) = (None, None);
        let mut sheets = Vec::new();
        for entry in entries {
            let only = match entry.kind.as_str() {
                "appearances" => Some(&mut appearances),
                "staticdata" => Some(&mut races),
                "staticmapdata" => Some(&mut blueprints),
                "proficiencies" => Some(&mut proficiencies),
                "map" => Some(&mut world),
                "fullmap" => Some(&mut chart),
                "sprite" => None,
                _ => continue,
            };
            if !is_name(&entry.file) {
                return Err(format!("'{}' is not the name of a file of this folder", entry.file));
            }
            if let Some(only) = only {
                *only = Some(entry.file.into_boxed_str());
                continue;
            }
            // ASSUMED(15.40): the client knows larger shapes, but no file of this version uses them.
            let size = match entry.shape {
                0 => (32, 32),
                1 => (32, 64),
                2 => (64, 32),
                3 => (64, 64),
                other => return Err(format!("'{}' has sprites of an unknown shape, {other}", entry.file)),
            };
            sheets.push(SheetFile { file: entry.file.into(), first: entry.first, last: entry.last, size });
        }
        sheets.sort_unstable_by_key(|sheet| sheet.first);
        sheets.shrink_to_fit();
        let appearances = appearances.ok_or("it has no appearances")?;
        Ok(Self { folder: folder.to_owned(), appearances, races, world, chart, blueprints, proficiencies, sheets })
    }

    pub(crate) fn appearances(&self) -> PathBuf {
        self.folder.join(&*self.appearances)
    }

    /// The file with the names of the creatures and the houses, if there is one.
    pub(crate) fn races(&self) -> Option<PathBuf> {
        self.races.as_ref().map(|file| self.folder.join(&**file))
    }

    /// The file that says what there is on the map of the world, if there is one.
    pub(crate) fn world(&self) -> Option<PathBuf> {
        self.world.as_ref().map(|file| self.folder.join(&**file))
    }

    /// The file with what is built in each house, if there is one.
    pub fn blueprints(&self) -> Option<PathBuf> {
        self.blueprints.as_ref().map(|file| self.folder.join(&**file))
    }

    /// The file with what each weapon teaches, if there is one.
    pub(crate) fn proficiencies(&self) -> Option<PathBuf> {
        self.proficiencies.as_ref().map(|file| self.folder.join(&**file))
    }

    /// The picture of the whole world, as if drawn on old paper.
    pub fn chart(&self) -> Option<PathBuf> {
        self.chart.as_ref().map(|file| self.folder.join(&**file))
    }

    /// Position of the sheet that has the sprite.
    pub(crate) fn sheet_of(&self, sprite: u32) -> Option<usize> {
        let index = self.sheets.partition_point(|sheet| sheet.first <= sprite).checked_sub(1)?;
        self.sheets.get(index).filter(|sheet| sprite <= sheet.last).map(|_| index)
    }

    pub(crate) fn sheet(&self, index: usize) -> Option<&SheetFile> {
        self.sheets.get(index)
    }
}

/// Whether it is a file of the folder itself.
pub(crate) fn is_name(file: &str) -> bool {
    !file.contains(['/', '\\', ':']) && !file.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(sprite: &str) -> Result<Catalog, String> {
        let text = format!(r#"[{{"type":"appearances","file":"a.dat"}},{{"type":"map","file":"m"}},{sprite}]"#);
        Catalog::read(Path::new("."), text.as_bytes())
    }

    #[test]
    fn a_sprite_is_found_only_in_the_sheet_that_has_it() {
        let sheet = |first, last| {
            format!(r#"{{"type":"sprite","file":"s","spritetype":3,"firstspriteid":{first},"lastspriteid":{last}}}"#)
        };
        let catalog = read(&[sheet(200, 235), sheet(100, 135)].join(",")).unwrap();
        assert_eq!(
            [99, 100, 135, 136, 200, 236].map(|id| catalog.sheet_of(id)),
            [None, Some(0), Some(0), None, Some(1), None]
        );
    }

    #[test]
    fn files_outside_the_folder_and_unknown_shapes_are_refused() {
        assert!(read(r#"{"type":"sprite","file":"../../secret"}"#).is_err());
        assert!(read(r#"{"type":"sprite","file":"C:secret"}"#).is_err());
        assert!(read(r#"{"type":"sprite","file":"s","spritetype":9}"#).is_err());
    }
}
