// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Brings the routes of the OTClient and of its older bots. Nothing of a file is ever run: what has no step here, as a piece
//! of Lua, is only counted and told to the player.

mod cfg;
mod json;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use kinetix_bot::{MOST_STEPS, Step};
use kinetix_core::{Position, Way};

use crate::settings::Kept;

/// Where the player puts the files, beside the routes.
const FOLDER: &str = "routes/import";
/// Where the OTClient keeps its own, inside the folder of the programs of the player.
const OTCLIENT: &str = "otcr/otclient/otclient";
const ITS_ROUTES: &str = "bot-routes";
/// Each folder of the older bot has one of these with its routes.
const OLDER: &str = "bot";
const OLDER_ROUTES: &str = "cavebot_configs";
const MOST_BYTES: u64 = 1024 * 1024;
/// Files looked at in one folder, and shown in all.
const MOST_LOOKED: usize = 500;
const MOST: usize = 200;
/// Kinds of steps that were left out and are told by name.
const MOST_KINDS: usize = 20;
const LONGEST_KIND: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    /// The folder it is in.
    pub group: String,
    path: PathBuf,
}

/// What there was in a file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub steps: Vec<Step>,
    /// What is not in the route, and how many times.
    pub left: BTreeMap<String, u32>,
    /// Stairs of which the direction is not in the file.
    pub guessed: u32,
}

impl Brought {
    /// Without a step, it is something that there is none for.
    fn add(&mut self, kind: &str, step: Option<Step>) {
        match step {
            Some(step) if self.steps.len() < MOST_STEPS => self.steps.push(step),
            _ => {
                let kind: String = kind.chars().filter(|letter| letter.is_alphanumeric()).take(LONGEST_KIND).collect();
                if self.left.len() < MOST_KINDS || self.left.contains_key(&kind) {
                    *self.left.entry(kind).or_default() += 1;
                }
            }
        }
    }
}

/// The folder of the player, which may not be there yet.
pub fn folder(shared: Option<&Kept>) -> Option<PathBuf> {
    Some(shared?.folder()?.join(FOLDER))
}

/// All the files that can be brought: the ones that the player put in the folder, and the ones of the OTClient.
pub fn sources(shared: Option<&Kept>) -> Vec<Source> {
    let own = folder(shared).map(|folder| files_in(&folder)).unwrap_or_default();
    let otclient = std::env::var_os("APPDATA").filter(|_| shared.is_some() && !cfg!(test));
    let its = otclient.map(|folder| of_otclient(&PathBuf::from(folder).join(OTCLIENT))).unwrap_or_default();
    let mut all = [own, its].concat();
    all.truncate(MOST);
    all
}

fn of_otclient(folder: &Path) -> Vec<Source> {
    let mut found = files_in(&folder.join(ITS_ROUTES));
    let groups = fs::read_dir(folder.join(OLDER)).into_iter().flatten().flatten().take(MOST_LOOKED);
    for group in groups {
        let name = group.file_name().to_string_lossy().into_owned();
        let files = files_in(&group.path().join(OLDER_ROUTES));
        found.extend(files.into_iter().map(|file| Source { group: name.clone(), ..file }));
    }
    found
}

fn files_in(folder: &Path) -> Vec<Source> {
    let group = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let files = fs::read_dir(folder).into_iter().flatten().flatten().take(MOST_LOOKED).map(|file| file.path());
    let known = files.filter(|path| path.is_file() && (is(path, "json") || is(path, "cfg")));
    let source = |path: PathBuf| {
        let name = path.file_stem()?.to_string_lossy().into_owned();
        Some(Source { name, group: group.clone(), path })
    };
    let mut found: Vec<_> = known.filter_map(source).collect();
    found.sort_by_key(|source| source.name.to_lowercase());
    found
}

fn is(path: &Path, kind: &str) -> bool {
    path.extension().is_some_and(|other| other.eq_ignore_ascii_case(kind))
}

/// `None` when it cannot be read or is no route.
pub fn read(source: &Source) -> Option<Brought> {
    let mut bytes = Vec::new();
    File::open(&source.path).ok()?.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    // The older ones may be in any alphabet.
    let text = String::from_utf8_lossy(&bytes);
    let brought = if is(&source.path, "json") { json::read(&text)? } else { cfg::read(&text) };
    (!brought.steps.is_empty()).then_some(brought)
}

/// A name that a route can have, from the one of the file.
pub fn free_name(name: &str, problem: impl Fn(&str) -> Option<&'static str>) -> Option<String> {
    let plain: String = name.chars().map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect();
    let words: Vec<_> = plain.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(30).collect();
    let name = if name.is_empty() { "Route" } else { name.trim() };
    let numbered = (2..1_000).map(|number| format!("{name} {number}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|name| problem(name).is_none())
}

/// The older bot walked on the stairs as on any other tile. What comes after them is on another floor.
fn mark_stairs(brought: &mut Brought) {
    let after: Vec<_> = brought.steps.iter().skip(1).map(Step::place).collect();
    for (step, after) in brought.steps.iter_mut().zip(after) {
        if let (&mut Step::Walk(at), Some(after)) = (&mut *step, after)
            && after.z != at.z
        {
            *step = Step::Stairs(at, toward(at, after));
            brought.guessed += 1;
        }
    }
}

fn toward(from: Position, to: Position) -> Way {
    let side = |from: u16, to: u16| (i32::from(to) - i32::from(from)).signum();
    let sides = (side(from.x, to.x), side(from.y, to.y));
    Way::ALL.into_iter().find(|way| way.offset() == sides).unwrap_or(Way::North)
}

#[cfg(test)]
mod tests;
