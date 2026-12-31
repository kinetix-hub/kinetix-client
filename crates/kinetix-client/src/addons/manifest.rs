// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `addon.toml`: who made an addon and what it asks for.

use std::io::Read as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};
use kinetix_script::Permission;
use toml::{Table, Value as Kind};

/// The version of what addons can use. It goes up when something they use changes or goes away.
pub const API: i64 = 1;
const MOST_BYTES: u64 = 16 * 1024;
const KNOWN: [&str; 7] = ["id", "name", "version", "api", "author", "about", "permissions"];

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// The name of its folder.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub about: String,
    pub api: i64,
    pub permissions: Vec<Permission>,
}

impl Manifest {
    pub fn open(folder: &Path, id: &str) -> Result<Self> {
        let mut text = String::new();
        std::fs::File::open(folder.join("addon.toml"))?.take(MOST_BYTES).read_to_string(&mut text)?;
        Self::read(&text.parse()?, id)
    }

    /// What is shown of one whose file has a mistake.
    pub fn unread(id: &str) -> Self {
        let empty = String::new;
        let name = id.chars().filter(|letter| !letter.is_control()).take(40).collect();
        let id = id.to_owned();
        Self { id, name, version: empty(), author: empty(), about: empty(), api: API, permissions: Vec::new() }
    }

    fn read(table: &Table, folder: &str) -> Result<Self> {
        if let Some(name) = table.keys().find(|name| !KNOWN.contains(&name.as_str())) {
            bail!("'{name}' is not one of: {}", KNOWN.join(", "));
        }
        let text = |name: &str, most: usize| {
            let text = table.get(name).and_then(Kind::as_str).with_context(|| format!("needs the text '{name}'"))?;
            let is_good = text.chars().count() <= most && !text.contains(char::is_control);
            ensure!(is_good, "'{name}' has a line break or more than {most} letters");
            Ok(text.to_owned())
        };
        let id = text("id", 40)?;
        ensure!(id == folder, "the id '{id}' must be the name of the folder, '{folder}'");
        let is_letter = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        ensure!(
            id.starts_with(|first: char| first.is_ascii_lowercase()) && id.chars().all(is_letter),
            "the id only has lowercase letters without accents, digits and '-', and begins with a letter"
        );
        let asked = match table.get("permissions") {
            None => &[][..],
            Some(asked) => asked.as_array().context("'permissions' must be a list")?,
        };
        let mut permissions = Vec::new();
        for name in asked {
            let name = name.as_str().context("a permission must be a text")?;
            let known = || Permission::ALL.map(Permission::name).join(", ");
            let permission = Permission::named(name);
            permissions
                .push(permission.with_context(|| format!("the permission '{name}' is not one of: {}", known()))?);
        }
        permissions.sort_unstable();
        permissions.dedup();
        Ok(Self {
            id,
            name: text("name", 40)?,
            version: text("version", 20)?,
            author: text("author", 40)?,
            about: if table.contains_key("about") { text("about", 200)? } else { String::new() },
            api: table.get("api").and_then(Kind::as_integer).context("needs the number 'api'")?,
            permissions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "id = 'my-addon'\nname = 'Mine'\nversion = '1.0'\nauthor = 'Ana'\napi = 1\n";

    fn read(more: &str) -> Result<Manifest, String> {
        Manifest::read(&format!("{GOOD}{more}").parse().unwrap(), "my-addon").map_err(|error| format!("{error:#}"))
    }

    #[test]
    fn mistakes_are_explained() {
        assert_eq!(read("").unwrap().permissions, []);
        assert_eq!(read("permissions = ['act.chat', 'read.chat', 'act.chat']").unwrap().permissions.len(), 2);
        assert!(read("permissions = ['act.trade']").unwrap_err().contains("read.player"));
        assert!(read("permissions = 'act.chat'").unwrap_err().contains("a list"));
        assert!(read("[dependencies]").unwrap_err().contains("not one of"));
        assert!(read("about = \"a\\nb\"").unwrap_err().contains("line break"));
        let other = |text: &str, folder: &str| Manifest::read(&text.parse().unwrap(), folder).unwrap_err().to_string();
        assert!(other(GOOD, "other").contains("name of the folder"));
        assert!(other(&GOOD.replace("my-addon", "../my"), "../my").contains("lowercase"));
        assert!(other(&GOOD.replace("my-addon", "a.b"), "a.b").contains("lowercase"));
        assert!(other(&GOOD.replace("api = 1", ""), "my-addon").contains("'api'"));
    }
}
