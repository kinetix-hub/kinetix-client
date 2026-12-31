// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::fmt;

/// Past this many changes in one frame, everything is looked at again instead of listing them.
const MOST_CHANGES: usize = 1024;

/// What the interface can show. Mirrors what scripts can hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
}

impl Value {
    /// An empty text counts as nothing, so that `if` can hide what has nothing to say.
    pub fn is_true(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false)) && !matches!(self, Self::Text(text) if text.is_empty())
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// One with parts, each with its name.
    pub fn map<'a>(parts: impl IntoIterator<Item = (&'a str, Self)>) -> Self {
        Self::Map(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
    }

    /// About how much memory it uses.
    pub fn weight(&self) -> usize {
        let inside: usize = match self {
            Self::Nil | Self::Bool(_) | Self::Number(_) => 0,
            Self::Text(text) => text.len(),
            Self::List(list) => list.iter().map(Self::weight).sum(),
            Self::Map(map) => map.iter().map(|(key, value)| key.len() + value.weight()).sum(),
        };
        size_of::<Self>() + inside
    }

    /// One of its parts, by the name, or by the place in a list.
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Map(map) => map.get(key),
            Self::List(list) => list.get(key.parse::<usize>().ok()?),
            _ => None,
        }
    }

    fn child_mut(&mut self, key: &str) -> Option<&mut Self> {
        match self {
            Self::List(list) => list.get_mut(key.parse::<usize>().ok()?),
            Self::Map(map) => Some(map.entry(key.to_owned()).or_default()),
            Self::Nil => {
                *self = Self::Map(BTreeMap::new());
                self.child_mut(key)
            }
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nil => Ok(()),
            Self::Bool(value) => value.fmt(formatter),
            Self::Number(number) => number.fmt(formatter),
            Self::Text(text) => formatter.write_str(text),
            Self::List(list) => write!(formatter, "[{} items]", list.len()),
            Self::Map(_) => formatter.write_str("{...}"),
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f64> for Value {
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}

impl From<u32> for Value {
    fn from(number: u32) -> Self {
        Self::Number(number.into())
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<toml::Value> for Value {
    fn from(value: toml::Value) -> Self {
        match value {
            toml::Value::Boolean(value) => Self::Bool(value),
            toml::Value::Integer(number) => Self::Number(number as f64),
            toml::Value::Float(number) => Self::Number(number),
            toml::Value::String(text) => Self::Text(text),
            toml::Value::Datetime(date) => Self::Text(date.to_string()),
            toml::Value::Array(list) => Self::List(list.into_iter().map(Self::from).collect()),
            toml::Value::Table(map) => Self::Map(map.into_iter().map(|(key, value)| (key, value.into())).collect()),
        }
    }
}

/// The data the interface shows. Remembers what changed, so only what shows it is updated.
#[derive(Debug, Default)]
pub struct Store {
    root: Value,
    changed: Vec<String>,
}

impl Store {
    pub fn new(root: Value) -> Self {
        Self { root, changed: Vec::new() }
    }

    pub fn get(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(&self.root, |value, key| value.get(key))
    }

    /// Returns false when the path goes through something that has no parts, or past the end of a list.
    pub fn set(&mut self, path: &str, value: Value) -> bool {
        let Some(place) = path.split('.').try_fold(&mut self.root, |value, key| value.child_mut(key)) else {
            return false;
        };
        if *place != value {
            *place = value;
            self.mark(path);
        }
        true
    }

    /// Adds to the end of a list, which loses its first ones when it has too many.
    pub fn push(&mut self, path: &str, value: Value, most: usize) {
        let Some(place) = path.split('.').try_fold(&mut self.root, |value, key| value.child_mut(key)) else { return };
        if !matches!(place, Value::List(_)) {
            *place = Value::List(Vec::new());
        }
        if let Value::List(list) = place {
            list.push(value);
            list.drain(..list.len().saturating_sub(most));
        }
        self.mark(path);
    }

    fn mark(&mut self, path: &str) {
        if self.changed.len() >= MOST_CHANGES {
            self.changed.clear();
            self.changed.push(String::new());
        } else {
            self.changed.push(path.to_owned());
        }
    }

    /// What changed since the interface was last updated. An empty path is everything.
    pub fn changes(&self) -> &[String] {
        &self.changed
    }

    pub(crate) fn remove(&mut self, key: &str) {
        if let Value::Map(map) = &mut self.root {
            map.remove(key);
        }
    }

    pub(crate) fn take_changes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.changed)
    }
}

/// Whether a change in one path can be seen through the other: `player` and `player.name`, but not `player2`.
pub fn overlap(one: &str, other: &str) -> bool {
    let (short, long) = if one.len() <= other.len() { (one, other) } else { (other, one) };
    short.is_empty() || long.strip_prefix(short).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_changes_are_remembered() {
        let mut store = Store::default();
        assert!(store.set("player.name", Value::Text("Ana".into())));
        assert!(store.set("player.name", Value::Text("Ana".into())));
        assert_eq!(store.take_changes(), ["player.name"]);
        assert!(!store.set("player.name.first", Value::Nil));
        store.set("list", Value::List(vec![Value::Nil]));
        assert!(!store.set("list.5", Value::Nil));
    }

    #[test]
    fn the_list_of_changes_has_a_limit() {
        let mut store = Store::default();
        for number in 0..5000 {
            store.set("counter", Value::Number(f64::from(number)));
        }
        let changes = store.take_changes();
        assert!(changes.len() <= MOST_CHANGES && changes.contains(&String::new()));
    }

    #[test]
    fn paths_overlap_by_whole_names() {
        assert!(overlap("player", "player.name") && overlap("player.name", "player") && overlap("", "any"));
        assert!(!overlap("player", "player2") && !overlap("player.name", "player.level"));
    }
}
