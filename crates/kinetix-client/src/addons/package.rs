// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! An addon that comes packed in a `.zip`. Nothing of it is believed: it may have been made to write where it should not.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use zip::ZipArchive;

use super::Manifest;

/// The client does not read more files than these from an addon.
const MOST_FILES: usize = 200;
const MOST_FOLDERS: usize = 4;
/// Of all of them, once they are unpacked.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
const LONGEST_NAME: usize = 60;
/// Nothing that the system could run.
const KINDS: [&str; 7] = ["toml", "luau", "ui", "css", "png", "md", "txt"];
/// Windows does not see them as files, whatever comes after the dot.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Where the addons of a player are, and the ones that are changing.
pub struct Places {
    pub own: PathBuf,
    /// Where it is unpacked, before it is known to be good.
    coming: PathBuf,
    /// What was taken away stays here until the next time, because the player may have changed it.
    replaced: PathBuf,
}

impl Places {
    /// The three are in the same folder, so that an addon goes from one to the other at once.
    pub fn of(folder: &Path) -> Self {
        let place = |name| folder.join(name);
        Self { own: place("addons"), coming: place("addons-coming"), replaced: place("addons-replaced") }
    }

    /// Puts an addon among the ones of the player. `is_expected` sees what it says of itself.
    pub fn install(&self, packed: &[u8], id: &str, is_expected: impl Fn(&Manifest) -> bool) -> Result<()> {
        let coming = self.coming.join(id);
        forget(&coming)?;
        let unpacked = unpack(packed, id, &coming).and_then(|()| {
            let manifest = Manifest::open(&coming, id)?;
            ensure!(is_expected(&manifest), "it is not what the list says");
            Ok(())
        });
        let installed = unpacked.and_then(|()| {
            self.remove(id)?;
            fs::create_dir_all(&self.own)?;
            fs::rename(&coming, self.own.join(id)).map_err(|error| {
                // The one that was there comes back.
                let _ = fs::rename(self.replaced.join(id), self.own.join(id));
                error.into()
            })
        });
        if installed.is_err() {
            forget(&coming)?;
        }
        installed
    }

    /// Whether the player has it, and not only the client.
    pub fn has(&self, id: &str) -> bool {
        self.own.join(id).is_dir()
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let own = self.own.join(id);
        if !own.exists() {
            return Ok(());
        }
        let replaced = self.replaced.join(id);
        forget(&replaced)?;
        fs::create_dir_all(&self.replaced)?;
        fs::rename(&own, &replaced).with_context(|| own.display().to_string())
    }
}

fn forget(folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder).with_context(|| folder.display().to_string())?;
    }
    Ok(())
}

/// Everything in it has to be in a folder with the name of the addon.
fn unpack(packed: &[u8], id: &str, to: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(packed))?;
    ensure!(archive.len() <= MOST_FILES, "it has more than {MOST_FILES} files");
    let (mut left, mut seen) = (MOST_BYTES, BTreeSet::new());
    for at in 0..archive.len() {
        let mut file = archive.by_index(at)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name()?.into_owned();
        let parts = parts_of(&name, id).with_context(|| format!("the file '{name}' is not accepted"))?;
        // Windows does not tell large letters from small ones.
        ensure!(seen.insert(name.to_lowercase()), "the file '{name}' is there twice");
        ensure!(!file.is_symlink(), "'{name}' is a link");
        // The size that the archive says is not believed either.
        let mut bytes = Vec::new();
        file.by_ref().take(left + 1).read_to_end(&mut bytes)?;
        let Some(after) = left.checked_sub(bytes.len() as u64) else {
            bail!("it has more than {} MB", MOST_BYTES / 1024 / 1024)
        };
        left = after;
        let path: PathBuf = std::iter::once(to).chain(parts.into_iter().map(Path::new)).collect();
        fs::create_dir_all(path.parent().context("no folder")?)?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

/// The names below the folder of the addon, if each one is only a name.
fn parts_of<'a>(name: &'a str, id: &str) -> Option<Vec<&'a str>> {
    let parts: Vec<_> = name.strip_prefix(id)?.strip_prefix('/')?.split('/').collect();
    let is_letter = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
    let is_good = |part: &&str| {
        let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
        let is_port = stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt"));
        part.len() <= LONGEST_NAME
            && part.chars().all(is_letter)
            && !stem.is_empty()
            && !part.ends_with('.')
            && !is_port
            && !DEVICES.contains(&stem.as_str())
    };
    let kind = parts.last()?.rsplit_once('.').map(|(_, kind)| kind);
    let is_known = kind.map_or(parts.last() == Some(&"LICENSE"), |kind| KINDS.contains(&kind));
    (parts.len() <= MOST_FOLDERS && is_known && parts.iter().all(is_good)).then_some(parts)
}

#[cfg(test)]
mod tests;
