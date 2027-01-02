// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which addons there are, which ones the player turned on and what each one keeps.

pub mod gallery;
mod manifest;
mod package;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use kinetix_script::Permission;
use kinetix_ui::{Package, Value};
use toml::{Table, Value as Kind};

use crate::settings::Kept;
pub use manifest::Manifest;

const FILE: &str = "addons.toml";
const PART: &str = "on";
/// More than anyone uses, and few enough to show.
const MOST: usize = 64;
/// What is kept is written this long after it changed, and not at each letter.
const REST: Duration = Duration::from_secs(1);
/// The files of settings are not read past 64 KB.
const MOST_KEPT: usize = 60 * 1024;

/// Why an addon that is on does not work.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Made for another version of what addons can use.
    Api(i64),
    /// What is wrong in its files.
    Files(String),
    /// It was updated and wants more than the player allowed.
    AsksMore,
    /// It made too many mistakes, and was stopped.
    Stopped,
}

pub struct Addon {
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub problem: Option<Problem>,
}

#[derive(Default)]
pub struct Addons {
    kept: Option<Kept>,
    folders: Vec<PathBuf>,
    list: Vec<Addon>,
    /// The ones the player wants on, with what each one was allowed.
    on: BTreeMap<String, Vec<Permission>>,
    /// Those with something new to keep, and when.
    changed: BTreeMap<String, Instant>,
}

impl Addons {
    /// The addons of the player come before the ones that come with the client.
    pub fn open(kept: Option<Kept>, shipped: PathBuf) -> Self {
        let own = kept.as_ref().and_then(|kept| Some(kept.folder()?.join("addons")));
        if let Some(Err(error)) = own.as_ref().map(std::fs::create_dir_all) {
            eprintln!("the folder of addons could not be made: {error}");
        }
        let kept_on = kept.as_ref().and_then(|kept| kept.beside(FILE.as_ref())?.read(PART));
        let on = kept_on.as_ref().and_then(Kind::as_table).into_iter().flatten().map(|(id, allowed)| {
            let allowed = allowed.as_array().into_iter().flatten();
            (id.clone(), allowed.filter_map(|name| Permission::named(name.as_str()?)).collect())
        });
        let on = on.collect();
        let mut new = Self { kept, on, folders: own.into_iter().chain([shipped]).collect(), ..Self::default() };
        new.look();
        new
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Reads again what each folder says it is. An addon that was stopped stays so until it is turned on.
    pub fn look(&mut self) {
        let stopped: Vec<_> = self.list.iter().filter(|addon| addon.problem == Some(Problem::Stopped)).collect();
        let stopped: Vec<_> = stopped.iter().map(|addon| addon.manifest.id.clone()).collect();
        let mut list: Vec<Addon> = Vec::new();
        for place in &self.folders {
            let mut folders: Vec<_> =
                std::fs::read_dir(place).into_iter().flatten().filter_map(|entry| Some(entry.ok()?.path())).collect();
            folders.sort();
            for folder in folders.into_iter().filter(|folder| folder.is_dir()) {
                let id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if list.len() >= MOST || list.iter().any(|addon| addon.manifest.id == id) {
                    continue;
                }
                let (manifest, problem) = match Manifest::open(&folder, &id) {
                    Ok(manifest) if manifest.api != manifest::API => {
                        let problem = Problem::Api(manifest.api);
                        (manifest, Some(problem))
                    }
                    Ok(manifest) => (manifest, stopped.contains(&id).then_some(Problem::Stopped)),
                    Err(error) => (Manifest::unread(&id), Some(Problem::Files(format!("{id}/addon.toml: {error:#}")))),
                };
                list.push(Addon { folder, manifest, problem });
            }
        }
        self.list = list;
    }

    pub fn find(&self, id: &str) -> Option<&Addon> {
        self.list.iter().find(|addon| addon.manifest.id == id)
    }

    /// The ones to start, with what each one can read.
    pub fn wanted(&mut self) -> Vec<Package> {
        let mut wanted = Vec::new();
        for addon in &mut self.list {
            let Some(allowed) = self.on.get(&addon.manifest.id) else { continue };
            if addon.problem.is_some() {
                continue;
            }
            if addon.manifest.permissions.iter().any(|asked| !allowed.contains(asked)) {
                addon.problem = Some(Problem::AsksMore);
                continue;
            }
            let reads = addon.manifest.permissions.iter().flat_map(|permission| permission.reads());
            wanted.push(Package {
                id: addon.manifest.id.clone(),
                folder: addon.folder.clone(),
                reads: reads.map(|area| (*area).to_owned()).collect(),
            });
        }
        wanted
    }

    /// The player allowed everything it asks for, or does not want it any more.
    pub fn turn(&mut self, id: &str, on: bool) {
        let Some(addon) = self.list.iter_mut().find(|addon| addon.manifest.id == id) else { return };
        if on {
            // What was shown to the player, even if the file has already changed.
            self.on.insert(id.to_owned(), addon.manifest.permissions.clone());
            if matches!(addon.problem, Some(Problem::AsksMore | Problem::Stopped)) {
                addon.problem = None;
            }
        } else {
            self.on.remove(id);
        }
        self.keep_on();
    }

    pub fn fail(&mut self, id: &str, problem: Problem) {
        if let Some(addon) = self.list.iter_mut().find(|addon| addon.manifest.id == id) {
            addon.problem = Some(problem);
        }
    }

    fn keep_on(&self) {
        let Some(kept) = self.kept.as_ref().and_then(|kept| kept.beside(FILE.as_ref())) else { return };
        let names = |allowed: &[Permission]| allowed.iter().map(|one| Kind::from(one.name())).collect::<Vec<_>>();
        let on: Table = self.on.iter().map(|(id, allowed)| (id.clone(), names(allowed).into())).collect();
        if let Err(error) = kept.keep(PART, Some(on.into())) {
            eprintln!("which addons are on could not be saved: {error:#}");
        }
    }

    /// What the window of addons shows.
    pub fn shown(&self) -> Value {
        let text = |text: &str| Value::Text(text.to_owned());
        let list = self.list.iter().map(|addon| {
            let own = &addon.manifest;
            let is_on = self.on.contains_key(&own.id);
            let state = match &addon.problem {
                Some(_) => "broken",
                None if is_on => "on",
                None => "off",
            };
            let (problem, detail) = match &addon.problem {
                None => ("", String::new()),
                Some(Problem::Api(asked)) => ("api", asked.to_string()),
                Some(Problem::Files(detail)) => ("files", detail.clone()),
                Some(Problem::AsksMore) => ("asks-more", String::new()),
                Some(Problem::Stopped) => ("stopped", String::new()),
            };
            // In the names of texts a dot separates the parts.
            let asks = own.permissions.iter().map(|permission| text(&permission.name().replace('.', "-")));
            let can_start = !matches!(addon.problem, Some(Problem::Api(_) | Problem::Files(_)));
            let parts = [
                ("id", text(&own.id)),
                ("name", text(&own.name)),
                ("version", text(&own.version)),
                ("author", text(&own.author)),
                ("about", text(&own.about)),
                ("state", text(state)),
                ("problem", text(problem)),
                ("detail", text(&detail)),
                ("asks", if own.permissions.is_empty() { Value::Nil } else { Value::List(asks.collect()) }),
                ("can-start", Value::Bool(can_start && state != "on")),
                ("can-stop", Value::Bool(is_on)),
            ];
            Value::Map(parts.map(|(name, value)| (name.to_owned(), value)).into())
        });
        if self.list.is_empty() { Value::Nil } else { Value::List(list.collect()) }
    }

    fn data(&self, id: &str) -> Option<Kept> {
        self.kept.as_ref()?.beside(format!("addons-data/{id}.toml").as_ref())
    }

    /// What the addon kept the last time.
    pub fn read(&self, id: &str) -> Value {
        self.data(id).and_then(|data| data.read("saved")).map_or(Value::Nil, Value::from)
    }

    /// Something that the addon keeps is new.
    pub fn mark(&mut self, id: &str, now: Instant) {
        if self.kept.is_some() {
            self.changed.entry(id.to_owned()).or_insert(now + REST);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.changed.values().min().copied()
    }

    /// Those whose time to be written has come, or one of them.
    pub fn due(&mut self, now: Option<Instant>, only: Option<&str>) -> Vec<String> {
        let is_due = |id: &str, at: &Instant| now.is_none_or(|now| *at <= now) && only.is_none_or(|only| only == id);
        let due: Vec<_> = self.changed.iter().filter(|(id, at)| is_due(id, at)).map(|(id, _)| id.clone()).collect();
        due.iter().for_each(|id| _ = self.changed.remove(id));
        due
    }

    /// Writes what an addon keeps. Fails when it is too much.
    pub fn keep(&self, id: &str, value: &Value) -> anyhow::Result<()> {
        let Some(data) = self.data(id) else { return Ok(()) };
        let kept = written(value);
        let size = kept.as_ref().map_or(0, |kept| kept.to_string().len());
        anyhow::ensure!(size <= MOST_KEPT, "{id}: 'own.saved' has more than {} KB and was not saved", MOST_KEPT / 1024);
        data.keep("saved", kept)
    }
}

/// `None` for what has nothing to be kept.
fn written(value: &Value) -> Option<Kind> {
    Some(match value {
        Value::Nil => return None,
        Value::Bool(value) => Kind::Boolean(*value),
        Value::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => Kind::Integer(*number as i64),
        Value::Number(number) => Kind::Float(*number),
        Value::Text(text) => Kind::String(text.clone()),
        Value::List(list) => Kind::Array(list.iter().filter_map(written).collect()),
        Value::Map(map) => {
            Kind::Table(map.iter().filter_map(|(key, value)| Some((key.clone(), written(value)?))).collect())
        }
    })
}
