// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `config/client.toml`: where the client connects and which pages its buttons open. It comes with the client, and is
//! not what the player chooses.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context as _, Result};
use kinetix_net::UpdateKey;
use kinetix_protocol::ServerKey;

use crate::settings::read;
use crate::update::Channel;

/// Each one is turned on in a button when the file has its address.
pub const LINKS: [&str; 9] = [
    "wheel-planner",
    "create-account",
    "recover-account",
    "create-character",
    "manage-account",
    "get-premium",
    "get-coins",
    "manual",
    "faq",
];

pub struct Configuration {
    /// Where the site answers to a login.
    pub login: String,
    /// Where the site has the advice that is shown below the login, if it has any.
    pub advice: Option<String>,
    /// Where the site receives the report of a client that ended by itself, if it does.
    pub reports: Option<String>,
    pub key: ServerKey,
    /// Who tells about new versions of the client, if somebody does.
    pub update: Option<Channel>,
    /// The list of addons, if there is one.
    pub gallery: Option<Channel>,
    /// Pages by their name, such as `get-coins`.
    links: BTreeMap<String, String>,
}

impl Configuration {
    pub fn open(path: &Path) -> Result<Self> {
        Self::from_table(&read(path).with_context(|| path.display().to_string())?)
            .with_context(|| path.display().to_string())
    }

    fn from_table(table: &toml::Table) -> Result<Self> {
        let server = table.get("server").and_then(toml::Value::as_table).context("no [server]")?;
        let text = |name: &str| server.get(name).and_then(toml::Value::as_str).with_context(|| format!("no '{name}'"));
        let mut links = BTreeMap::new();
        for (name, address) in table.get("links").and_then(toml::Value::as_table).into_iter().flatten() {
            let address = address.as_str().unwrap_or_default();
            if !LINKS.contains(&name.as_str()) {
                eprintln!("config: no button opens the link '{name}'");
            } else if address.starts_with("https://") || address.starts_with("http://") {
                links.insert(name.clone(), address.to_owned());
            } else if !address.is_empty() {
                // Anything else could start a program instead of the browser.
                eprintln!("config: the link '{name}' is not an address of the web");
            }
        }
        let optional = |name| text(name).ok().filter(|address| !address.is_empty()).map(str::to_owned);
        let (advice, reports) = (optional("advice"), optional("reports"));
        let key = ServerKey::from_hex(text("key")?)?;
        Ok(Self {
            login: text("login")?.to_owned(),
            advice,
            reports,
            key,
            update: channel(table, "update"),
            gallery: channel(table, "gallery"),
            links,
        })
    }

    pub fn link(&self, name: &str) -> Option<&str> {
        self.links.get(name).map(String::as_str)
    }

    #[cfg(test)]
    pub fn of_tests(login: &str, links: &[(&str, &str)]) -> Self {
        let links: toml::Table = links.iter().map(|(name, to)| ((*name).to_owned(), (*to).into())).collect();
        let server = [("login", login.to_owned()), ("key", format!("{}1", "C".repeat(255)))];
        let server: toml::Table = server.into_iter().map(|(name, value)| (name.to_owned(), value.into())).collect();
        Self::from_table(
            &[("server".to_owned(), server.into()), ("links".to_owned(), links.into())].into_iter().collect(),
        )
        .unwrap()
    }
}

/// Without its key nothing is brought: any program could be put in the place of the client.
fn channel(table: &toml::Table, name: &str) -> Option<Channel> {
    let update = table.get(name)?.as_table()?;
    let text = |name| update.get(name).and_then(toml::Value::as_str).filter(|text| !text.is_empty());
    let address = text("address")?.to_owned();
    let key = text("key").and_then(UpdateKey::from_hex);
    if key.is_none() {
        eprintln!("config: [{name}] is not used, because its key is not valid");
    }
    Some(Channel { address, key: key? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_can_only_be_of_the_web_and_a_wrong_one_takes_only_its_button() {
        let links = [
            ("get-coins", "https://example.com/coins"),
            ("manual", "file:///C:/Windows/notepad.exe"),
            ("faq", ""),
            ("unheard-of", "https://example.com"),
        ];
        let read = Configuration::of_tests("https://example.com/login", &links);
        assert_eq!(read.link("get-coins"), Some("https://example.com/coins"));
        assert!(["manual", "faq", "unheard-of"].iter().all(|name| read.link(name).is_none()));
    }

    #[test]
    fn without_the_server_or_its_key_there_is_an_error() {
        let read = |text: &str| Configuration::from_table(&text.parse().unwrap());
        assert!(read("").is_err() && read("[server]\nlogin = 'https://example.com'").is_err());
        assert!(read("[server]\nlogin = 'https://example.com'\nkey = 'zz'").is_err());
    }

    /// The model has every link, and a copy of it says what is missing instead of falling.
    #[test]
    fn the_model_has_every_link() {
        let model = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/client.example.toml")).unwrap();
        let links = model.get("links").and_then(toml::Value::as_table).unwrap();
        assert!(LINKS.iter().all(|name| links.contains_key(*name)) && links.len() == LINKS.len());
        assert!(Configuration::from_table(&model).is_err());
    }

    #[test]
    fn new_versions_are_only_looked_for_with_a_key() {
        let read = |text: &str| channel(&text.parse().unwrap(), "update");
        let address = "address = 'https://example.com/update.json'";
        // The key of the first example of RFC 8032.
        let key = "key = 'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a'";
        assert!(read(&format!("[update]\n{address}\n{key}")).is_some());
        assert!(
            ["", "[update]", &format!("[update]\n{address}"), &format!("[update]\n{key}")]
                .into_iter()
                .all(|text| read(text).is_none())
        );
    }
}
