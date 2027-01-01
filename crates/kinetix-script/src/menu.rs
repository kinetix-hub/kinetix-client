// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `ui.menu(entries, run)`: opens a menu where the pointer is. Each entry is `'-'`, a line between the others, or a
//! table with `id`, `text` and, if wanted, `shortcut`, `checked` and `disabled`. Instead of `text`, `tr` is the name of a
//! text of the language. `run` receives the id of the chosen.

use std::cell::RefCell;
use std::rc::Rc;

use kinetix_ui::Value;
use mlua::{Function, Lua, Table};

use crate::script::Command;

const MOST_ENTRIES: usize = 64;

/// What to do with the choice of the menu that is open.
pub type Chosen = Rc<RefCell<Option<Function>>>;

pub fn add_function(
    lua: &Lua,
    ui: &Table,
    chosen: &Chosen,
    command: &(impl Fn(Command) -> mlua::Result<()> + Clone + 'static),
) -> mlua::Result<()> {
    let (chosen, command) = (chosen.clone(), command.clone());
    ui.set(
        "menu",
        lua.create_function(move |_, (entries, run): (Table, Function)| {
            let entries = entries.sequence_values().take(MOST_ENTRIES + 1).map(|entry| read(&entry?));
            let entries = entries.collect::<mlua::Result<Vec<_>>>()?;
            if entries.is_empty() || entries.len() > MOST_ENTRIES {
                return Err(mlua::Error::runtime(format!("a menu has from 1 to {MOST_ENTRIES} entries")));
            }
            command(Command::Menu(entries))?;
            *chosen.borrow_mut() = Some(run);
            Ok(())
        })?,
    )
}

fn read(entry: &mlua::Value) -> mlua::Result<Value> {
    let wrong = || mlua::Error::runtime("an entry of a menu is '-' or a table with 'id' and 'text' or 'tr'");
    let table = match entry {
        mlua::Value::String(text) if text.as_bytes() == b"-" => return Ok(separator()),
        mlua::Value::Table(table) => table,
        _ => return Err(wrong()),
    };
    let text = |name: &str| table.get::<Option<String>>(name);
    let (key, shown) = (text("tr")?, text("text")?);
    let (Some(id), true) = (text("id")?, key.is_some() != shown.is_some()) else { return Err(wrong()) };
    let checked = table.get::<Option<bool>>("checked")?;
    let is_off = table.get::<Option<bool>>("disabled")?.unwrap_or_default();
    let mut entry = entry_of(&id, &shown.unwrap_or_default(), &text("shortcut")?.unwrap_or_default(), checked, is_off);
    if let (Value::Map(parts), Some(key)) = (&mut entry, key) {
        parts.insert("key".into(), Value::Text(key));
        parts.extend(text("name")?.map(|name| ("name".into(), Value::Text(name))));
    }
    Ok(entry)
}

pub fn separator() -> Value {
    Value::Map([("separator".to_owned(), Value::Bool(true))].into())
}

/// An entry as the window of the menu reads it.
pub fn entry_of(id: &str, text: &str, shortcut: &str, checked: Option<bool>, disabled: bool) -> Value {
    let written = |text: &str| Value::Text(text.to_owned());
    let parts = [
        ("id", written(id)),
        ("text", written(text)),
        ("shortcut", written(shortcut)),
        ("checkable", Value::Bool(checked.is_some())),
        ("checked", Value::Bool(checked.unwrap_or_default())),
        ("disabled", Value::Bool(disabled)),
    ];
    Value::Map(parts.map(|(name, value)| (name.to_owned(), value)).into())
}
