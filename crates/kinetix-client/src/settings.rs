// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Where the server is, which comes with the client, and what the player asked to be remembered.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use kinetix_protocol::ServerKey;

/// More than every button of the bars with its longest text.
const MOST_BYTES: u64 = 512 * 1024;
/// The name of a file has a limit in every system, and one letter can become many.
const LONGEST_NAME: usize = 180;

/// `assets/server.toml`.
pub struct Server {
    /// Where the site answers to a login.
    pub login: String,
    pub key: ServerKey,
    /// Pages of the site by their name, such as `recover`.
    pub pages: BTreeMap<String, String>,
}

impl Server {
    pub fn open(path: &Path) -> Result<Self> {
        Self::read(&read(path)?).with_context(|| path.display().to_string())
    }

    fn read(table: &toml::Table) -> Result<Self> {
        let text = |name: &str| table.get(name).and_then(toml::Value::as_str).with_context(|| format!("no '{name}'"));
        let mut pages = BTreeMap::new();
        for (name, address) in table.get("pages").and_then(toml::Value::as_table).into_iter().flatten() {
            let address = address.as_str().unwrap_or_default();
            // Anything else could start a program instead of the browser.
            if !address.starts_with("https://") && !address.starts_with("http://") {
                bail!("the page '{name}' is not an address of the web");
            }
            pages.insert(name.clone(), address.to_owned());
        }
        Ok(Self { login: text("login")?.to_owned(), key: ServerKey::from_hex(text("key")?)?, pages })
    }
}

/// What is kept for the player, in a folder that updates of the client do not touch.
#[derive(Clone)]
pub struct Kept {
    file: Option<PathBuf>,
}

impl Kept {
    pub fn open(folder: Option<PathBuf>) -> Self {
        Self { file: folder.or_else(folder_of_the_player).map(|folder| folder.join("settings.toml")) }
    }

    /// Another file, in the same folder or in one inside it.
    pub fn beside(&self, place: &Path) -> Option<Self> {
        Some(Self { file: Some(self.folder()?.join(place)) })
    }

    pub fn folder(&self) -> Option<&Path> {
        self.file.as_deref()?.parent()
    }

    pub fn exists(&self) -> bool {
        self.file.as_deref().is_some_and(Path::is_file)
    }

    pub fn read(&self, name: &str) -> Option<toml::Value> {
        read(self.file.as_deref()?).ok()?.remove(name)
    }

    pub fn email(&self) -> Option<String> {
        self.read("email")?.as_str().map(str::to_owned)
    }

    /// The password is never kept.
    pub fn keep_email(&self, email: Option<&str>) -> Result<()> {
        self.keep("email", email.map(Into::into))
    }

    /// Changes one thing and leaves the rest of the file as it is.
    pub fn keep(&self, name: &str, value: Option<toml::Value>) -> Result<()> {
        if self.read(name) == value {
            return Ok(());
        }
        let file = self.file.as_deref().context("this system does not say where to keep settings")?;
        let mut table = read(file).unwrap_or_default();
        match value {
            Some(value) => table.insert(name.into(), value),
            None => table.remove(name),
        };
        self.write(&table)
    }

    /// All that is in the file.
    pub fn all(&self) -> Option<toml::Table> {
        read(self.file.as_deref()?).ok()
    }

    /// Changes all of the file.
    pub fn write(&self, table: &toml::Table) -> Result<()> {
        let file = self.file.as_deref().context("this system does not say where to keep settings")?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // A computer that turns off now keeps the old file or the new one, never half of it.
        let written = file.with_extension("written");
        fs::write(&written, table.to_string())?;
        fs::rename(&written, file)?;
        Ok(())
    }

    /// Takes the file away.
    pub fn forget(&self) -> Result<()> {
        if let Some(file) = self.file.as_deref().filter(|file| file.is_file()) {
            fs::remove_file(file)?;
        }
        Ok(())
    }
}

/// A name that someone chose as the one of a file, which must never lead to another folder. Two names never have the
/// same file, unless only capital letters make them different.
pub fn file_named(kind: &str, name: &str) -> Option<String> {
    let mut file = format!("{kind}-");
    for byte in name.to_lowercase().bytes() {
        match byte {
            b'a'..=b'z' | b'0'..=b'9' => file.push(byte.into()),
            b' ' => file.push('_'),
            _ => file.push_str(&format!("%{byte:02x}")),
        }
    }
    (!name.is_empty() && file.len() <= LONGEST_NAME).then(|| format!("{file}.toml"))
}

fn read(path: &Path) -> Result<toml::Table> {
    let mut text = String::new();
    File::open(path)?.take(MOST_BYTES).read_to_string(&mut text)?;
    Ok(text.parse()?)
}

fn folder_of_the_player() -> Option<PathBuf> {
    let place = |name| std::env::var_os(name).filter(|place| !place.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        place("APPDATA").map(|folder| folder.join("Kinetix"))
    } else if cfg!(target_os = "macos") {
        place("HOME").map(|home| home.join("Library/Application Support/Kinetix"))
    } else {
        let folder = place("XDG_CONFIG_HOME").or_else(|| place("HOME").map(|home| home.join(".config")));
        folder.map(|folder| folder.join("kinetix"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_can_only_be_of_the_web() {
        let key = format!("{}1", "C".repeat(255));
        let read = |page: &str| {
            let text = format!("login = 'https://example.com'\nkey = '{key}'\n[pages]\nrecover = '{page}'");
            Server::read(&text.parse().unwrap())
        };
        assert_eq!(read("https://example.com/recover").unwrap().pages.len(), 1);
        assert!(read("file:///C:/Windows/notepad.exe").is_err() && read("").is_err());
        assert!(Server::read(&"login = 'https://example.com'\nkey = 'zz'".parse().unwrap()).is_err());
        assert!(Server::read(&toml::Table::new()).is_err());
    }

    #[test]
    fn only_the_email_is_kept_and_the_rest_of_the_file_stays() {
        let folder = std::env::temp_dir().join(format!("kinetix-kept-{}", std::process::id()));
        let kept = Kept::open(Some(folder.clone()));
        assert_eq!(kept.email(), None);
        kept.keep_email(Some("ana@example.com")).unwrap();
        assert_eq!(kept.email().as_deref(), Some("ana@example.com"));
        let file = folder.join("settings.toml");
        fs::write(&file, "email = 'ana@example.com'\nother = 3\n").unwrap();
        kept.keep_email(None).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), "other = 3");
        fs::write(&file, "not a = file").unwrap();
        assert_eq!(kept.email(), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
