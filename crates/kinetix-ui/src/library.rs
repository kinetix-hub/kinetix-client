// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::UiError;
use crate::addon::Owner;
use crate::files;
use crate::locale::Locale;
use crate::markup::{self, Component, Document, Element};
use crate::style::Sheet;

/// The language every text exists in.
pub(crate) const BASE_LANGUAGE: &str = "en";

/// The files of the interface, read and checked. Nothing here is on the screen yet.
#[derive(Debug, Default, Clone)]
pub struct Library {
    pub(crate) components: HashMap<String, Component>,
    pub(crate) windows: BTreeMap<String, Element>,
    pub(crate) sheet: Sheet,
    scripts: Vec<(String, PathBuf)>,
    pub(crate) locales: BTreeMap<String, Arc<Locale>>,
    /// The addon of each window that is not of the client.
    pub(crate) owners: BTreeMap<String, Arc<Owner>>,
}

impl Library {
    /// Reads `foundation/`, `components/`, `shell/` and `windows/` of the interface, and a folder per language. All
    /// mistakes are returned at once, so they can be corrected in one go.
    pub fn load(interface: &Path, locales: &Path) -> Result<Arc<Self>, Vec<UiError>> {
        let mut library = Self::default();
        let mut errors = Vec::new();
        for area in ["foundation", "components", "shell", "windows"] {
            library.load_area(interface, area, &mut errors);
        }
        library.load_locales(locales, &mut errors);
        library.sheet.finish(&mut errors);
        let library = Arc::new(library);
        if errors.is_empty() {
            crate::tree::check(&library, |_| true, &mut errors);
        }
        if errors.is_empty() { Ok(library) } else { Err(errors) }
    }

    fn load_area(&mut self, interface: &Path, area: &str, errors: &mut Vec<UiError>) {
        let folder = interface.join(area);
        let paths = files::list(&folder).unwrap_or_else(|error| {
            errors.push(UiError::new(&files::name(interface, &folder), 0, error.to_string()));
            Vec::new()
        });
        for path in paths {
            let name = files::name(interface, &path);
            let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
            // `windows/<area>/<window>/` and `shell/<window>/`: what is there only changes that window. The rest
            // changes everything.
            let depth = match area {
                "windows" => Some(2),
                "shell" => Some(1),
                _ => None,
            };
            let window = depth.map(|depth| name.split('/').nth(depth).unwrap_or_default().to_owned());
            if extension == "luau" {
                if let Some(window) = window {
                    self.scripts.push((window, path));
                }
                continue;
            }
            if !matches!(extension, "ui" | "css") {
                continue;
            }
            let source = match files::read(&path) {
                Ok(source) => source,
                Err(error) => {
                    errors.push(UiError::new(&name, 0, error.to_string()));
                    continue;
                }
            };
            if extension == "css" {
                self.sheet.add(&name, &source, window.as_deref(), errors);
                continue;
            }
            match markup::parse(&name, &source) {
                Ok(Document::Component(tag, component)) => {
                    if self.components.insert(tag.clone(), component).is_some() {
                        errors.push(UiError::new(&name, 1, format!("there is already a component '{tag}'")));
                    }
                }
                Ok(Document::Window(element)) if window.as_deref() == Some(&element.id) => {
                    self.windows.insert(element.id.clone(), element);
                }
                Ok(Document::Window(element)) => {
                    errors.push(UiError::new(
                        &name,
                        element.line,
                        "the id of the window must be the name of its folder",
                    ));
                }
                Err(error) => errors.push(error),
            }
        }
    }

    fn load_locales(&mut self, folder: &Path, errors: &mut Vec<UiError>) {
        let mut found: BTreeMap<String, Locale> = BTreeMap::new();
        for path in files::list(folder).unwrap_or_default() {
            let name = files::name(folder, &path);
            let Some((language, inside)) = name.split_once('/') else {
                continue;
            };
            if path.extension().is_none_or(|extension| extension != "toml") {
                continue;
            }
            let area = path.file_stem().unwrap_or_default().to_string_lossy();
            let read = files::read(&path).map_err(|error| UiError::new(&name, 0, error.to_string()));
            let locale = found.entry(language.to_owned()).or_default();
            let is_server = inside.starts_with("server/");
            let added = read.and_then(|source| {
                if is_server { locale.add_phrases(&name, &source) } else { locale.add(&area, &name, &source) }
            });
            if let Err(error) = added {
                errors.push(error);
            }
        }
        let base = found.remove(BASE_LANGUAGE).unwrap_or_default();
        let known = found.iter().map(|(language, own)| (language.as_str(), own)).chain([(BASE_LANGUAGE, &base)]);
        let names = Locale::names(known.map(|(language, own)| (language.to_owned(), own.name(language, &base))));
        let base = Arc::new(base.with_base(Arc::new(names)));
        self.locales =
            found.into_iter().map(|(name, locale)| (name, Arc::new(locale.with_base(base.clone())))).collect();
        self.locales.insert(BASE_LANGUAGE.to_owned(), base);
    }

    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.locales.keys().map(String::as_str)
    }

    /// The language with this name: `pt-BR` is `pt` when there is nothing nearer.
    pub fn find_language(&self, asked: &str) -> Option<&str> {
        let asked = asked.to_lowercase().replace('_', "-");
        let (family, _) = asked.split_once('-').unwrap_or((&asked, ""));
        let find = |name: &str| self.languages().find(|known| known.to_lowercase() == name);
        find(&asked).or_else(|| find(family))
    }

    /// The language asked for, or English when it does not exist.
    pub fn locale(&self, language: &str) -> Arc<Locale> {
        self.locales.get(language).or_else(|| self.locales.get(BASE_LANGUAGE)).cloned().unwrap_or_default()
    }

    /// Window and file of each script.
    pub fn scripts(&self) -> &[(String, PathBuf)] {
        &self.scripts
    }
}
