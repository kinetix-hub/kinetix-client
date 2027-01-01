// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The files of an addon, added to those of the client. An addon only sees what is its own and what the player let it
//! read; it changes nothing outside its windows.

use std::path::PathBuf;
use std::sync::Arc;

use crate::UiError;
use crate::expression::Expression;
use crate::files;
use crate::library::{BASE_LANGUAGE, Library};
use crate::markup::{self, Document};
use crate::tree;

/// More than any addon needs. A folder with a whole disk inside must not stop the client.
const MOST_FILES: usize = 200;
/// How an addon calls its own part of the data.
const OWN: &str = "own";
/// What every addon can read.
const FREE: &str = "client";
/// They would take the keyboard or the mouse from the game.
const RESERVED: [&str; 4] = ["beside", "main", "modal", "popup"];
/// They change what they are given.
const WRITES: [&str; 7] = ["value", "toggle", "set", "drag", "pull", "step", "dismiss"];

/// An addon to add.
#[derive(Debug, Clone)]
pub struct Package {
    pub id: String,
    pub folder: PathBuf,
    /// Parts of the data that it can show, besides its own.
    pub reads: Vec<String>,
}

/// Whose window it is.
#[derive(Debug)]
pub struct Owner {
    pub id: String,
    pub reads: Vec<String>,
}

impl Owner {
    /// Where its data is, or why it cannot be used: `own.text` is at `addons.<id>.text`.
    fn place(&self, path: &str, writes: bool) -> Result<String, String> {
        // Of a copy of a component, such as whether a list is open.
        if path.starts_with('$') {
            return Ok(path.to_owned());
        }
        let own = format!("addons.{}", self.id);
        let is_inside =
            |place: &str| path.strip_prefix(place).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
        if is_inside(&own) {
            return Ok(path.to_owned());
        }
        if is_inside(OWN) {
            return Ok(path.replacen(OWN, &own, 1));
        }
        if writes {
            return Err(format!("an addon only changes what is in '{OWN}', and not '{path}'"));
        }
        if is_inside(FREE) || self.reads.iter().any(|place| is_inside(place)) {
            return Ok(path.to_owned());
        }
        Err(format!("the addon has no permission to read '{path}'"))
    }

    /// Checks everything an attribute uses, after its names were replaced by what they stand for.
    pub fn allow(&self, attribute: &str, mut value: Expression) -> Result<Expression, String> {
        if RESERVED.contains(&attribute) {
            return Err("an addon cannot use it".into());
        }
        let writes = WRITES.contains(&attribute) && matches!(value, Expression::Path(_));
        value.change_paths(&mut |path| {
            *path = self.place(path, writes)?;
            Ok(())
        })?;
        Ok(value)
    }
}

/// Whether a window or a component belongs to an addon by its name: `my-addon` or `my-addon-something`.
fn is_of(id: &str, name: &str) -> bool {
    name.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

impl Library {
    /// The same files and the ones of an addon. With a mistake in them, nothing of the addon is used.
    pub fn with_addon(&self, package: &Package) -> Result<Arc<Self>, Vec<UiError>> {
        let mut library = self.clone();
        let mut errors = Vec::new();
        let place: Arc<str> = format!("addons/{}", package.id).into();
        let paths = files::list(&package.folder).map_err(|error| vec![UiError::new(&place, 0, error.to_string())])?;
        if paths.len() > MOST_FILES {
            return Err(vec![UiError::new(&place, 0, format!("has more than {MOST_FILES} files"))]);
        }
        let owner = Arc::new(Owner { id: package.id.clone(), reads: package.reads.clone() });
        let mut names = Vec::new();
        let mut texts = Vec::new();
        for path in paths {
            let inside = files::name(&package.folder, &path);
            let name: Arc<str> = format!("{place}/{inside}").into();
            let Some((stem, extension)) = inside.rsplit_once('.') else { continue };
            let language = stem.strip_prefix("locales/").filter(|_| extension == "toml");
            let is_ours = matches!(extension, "ui" | "css");
            if !is_ours && language.is_none() {
                continue;
            }
            let source = match files::read(&path) {
                Ok(source) => source,
                Err(error) => {
                    errors.push(UiError::new(&name, 0, error.to_string()));
                    continue;
                }
            };
            if let Some(language) = language {
                texts.push((language.to_owned(), name, source));
                continue;
            }
            if !is_of(&package.id, stem) {
                errors.push(UiError::new(&name, 0, format!("the name must begin with '{}'", package.id)));
                continue;
            }
            if extension == "css" {
                library.sheet.add(&name, &source, Some(stem), &mut errors);
                continue;
            }
            let is_taken = library.windows.contains_key(stem) || library.components.contains_key(stem);
            let wrong = |reason: &str| UiError::new(&name, 1, reason);
            match markup::parse(&name, &source) {
                _ if is_taken => errors.push(wrong("there is already something with this name")),
                Ok(Document::Window(element)) if element.id == stem => {
                    library.owners.insert(stem.to_owned(), owner.clone());
                    library.windows.insert(stem.to_owned(), element);
                    names.push(stem.to_owned());
                }
                Ok(Document::Component(tag, component)) if tag == stem => {
                    library.components.insert(tag, component);
                    names.push(stem.to_owned());
                }
                Ok(_) => errors
                    .push(wrong("the id of the window, or the name of the component, must be the one of the file")),
                Err(error) => errors.push(error),
            }
        }
        library.add_texts(&package.id, &texts, &mut errors);
        library.sheet.finish(&mut errors);
        let library = Arc::new(library);
        if errors.is_empty() {
            tree::check(&library, |name| names.iter().any(|own| own == name), &mut errors);
        }
        if errors.is_empty() { Ok(library) } else { Err(errors) }
    }

    /// `title` in the file of a language becomes `<id>.title`. Who does not write in English is shown as it wrote.
    fn add_texts(&mut self, id: &str, texts: &[(String, Arc<str>, String)], errors: &mut Vec<UiError>) {
        let mut base = (*self.locale(BASE_LANGUAGE)).clone();
        let first = texts.iter().find(|(language, ..)| language == BASE_LANGUAGE).or(texts.first());
        if let Some((_, name, source)) = first {
            errors.extend(base.add(id, name, source).err());
        }
        let base = Arc::new(base);
        for (language, locale) in &mut self.locales {
            if language == BASE_LANGUAGE {
                *locale = base.clone();
                continue;
            }
            let mut own = (**locale).clone().with_base(base.clone());
            if let Some((_, name, source)) = texts.iter().find(|(known, ..)| known == language) {
                errors.extend(own.add(id, name, source).err());
            }
            *locale = Arc::new(own);
        }
    }

    pub(crate) fn owner(&self, window: &str) -> Option<Arc<Owner>> {
        self.owners.get(window).cloned()
    }

    pub fn windows_of<'a>(&'a self, addon: &'a str) -> impl Iterator<Item = &'a str> {
        self.owners.iter().filter(move |(_, owner)| owner.id == addon).map(|(window, _)| window.as_str())
    }

    /// The windows of every addon.
    pub fn addon_windows(&self) -> impl Iterator<Item = &str> {
        self.owners.keys().map(String::as_str)
    }
}
