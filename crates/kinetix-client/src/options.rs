// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player chose in the options: how it begins, what of it is remembered and how the rest of the client reads
//! it.

mod choices;
mod sound;

use std::time::{Duration, Instant};

use kinetix_ui::Value;
use toml::Value as Kind;

pub use choices::{Buttons, Choices, Light, Lines, Log, LootColor, Marks, OverMap, Seen};

use crate::button_bar;
use crate::settings::Kept;
use crate::stage::Stage;

pub const OPTIONS: &str = "options";
/// Told by others, or only of the window while it is open.
const NOT_KEPT: [&str; 4] = ["page", "group", "language", "action-bars"];
/// A slider changes many times before it stops.
const REST: Duration = Duration::from_millis(500);
/// What the choices of a text say when it can be anything, such as the name of something in this computer.
const ANYTHING: &str = "anything";
const LONGEST_TEXT: usize = 200;
const LONGEST_LIST: usize = 100;

/// How the options begin, the limits of the numbers and what can be chosen for each text.
struct Rules {
    options: Value,
    limits: Value,
    choices: Value,
}

impl Rules {
    fn read() -> Self {
        let mut rules: toml::Table = toml::from_str(include_str!("options/defaults.toml")).unwrap_or_default();
        let mut take = |name: &str| rules.remove(name).map(Value::from).unwrap_or_default();
        Self { options: take(OPTIONS), limits: take("limits"), choices: take("choices") }
    }

    /// Puts what was kept in the place of what is there. It comes from a file that anyone can change, so that what makes
    /// no sense is left out.
    fn mix(options: &mut Value, kept: &Kind, limits: Option<&Value>, choices: Option<&Value>) {
        match (options, kept) {
            (Value::Map(parts), Kind::Table(kept)) => {
                for (name, part) in parts.iter_mut().filter(|(name, _)| !NOT_KEPT.contains(&name.as_str())) {
                    if let Some(kept) = kept.get(name) {
                        let of = |rules: Option<&Value>| rules?.get(name).cloned();
                        Self::mix(part, kept, of(limits).as_ref(), of(choices).as_ref());
                    }
                }
            }
            (Value::Bool(now), Kind::Boolean(kept)) => *now = *kept,
            (Value::Number(now), Kind::Integer(kept)) => {
                if let Some(Value::List(ends)) = limits
                    && let [Value::Number(least), Value::Number(most)] = ends.as_slice()
                {
                    *now = (*kept as f64).clamp(*least, *most);
                }
            }
            (Value::Text(now), Kind::String(kept)) => {
                let is_known = |one: &Value| matches!(one, Value::Text(one) if one == kept);
                let is_right = match choices {
                    Some(Value::List(known)) => known.iter().any(is_known),
                    Some(Value::Text(rule)) => rule == ANYTHING && kept.len() <= LONGEST_TEXT,
                    _ => false,
                };
                if is_right {
                    now.clone_from(kept);
                }
            }
            // Of names. Which of them are known is looked at when all of them are there.
            (Value::List(now), Kind::Array(kept)) if kept.len() <= LONGEST_LIST => {
                *now = kept.iter().filter_map(Kind::as_str).map(Value::from).collect();
            }
            _ => {}
        }
    }
}

/// What is not as it began. What the player never touched follows the client when it changes.
fn changed(now: &Value, first: &Value) -> Option<Kind> {
    match (now, first) {
        (Value::Map(now), Value::Map(first)) => {
            let parts = now.iter().filter(|(name, _)| !NOT_KEPT.contains(&name.as_str()));
            let parts = parts.filter_map(|(name, now)| Some((name.clone(), changed(now, first.get(name)?)?)));
            Some(parts.collect::<toml::Table>()).filter(|table| !table.is_empty()).map(Kind::Table)
        }
        _ if now == first => None,
        (Value::Bool(now), _) => Some((*now).into()),
        (Value::Number(now), _) => Some((now.round() as i64).into()),
        (Value::Text(now), _) => Some(now.as_str().into()),
        (Value::List(now), _) => {
            let names = now.iter().filter_map(|name| if let Value::Text(name) = name { Some(name) } else { None });
            Some(Kind::Array(names.map(|name| name.as_str().into()).collect()))
        }
        _ => None,
    }
}

/// Puts in the data how the options begin.
pub fn begin(stage: &mut Stage) {
    let rules = Rules::read();
    stage.change("defaults", rules.options.clone());
    stage.change(OPTIONS, rules.options);
    if let Value::Map(choices) = rules.choices {
        choices.into_iter().for_each(|(name, list)| stage.change(&format!("choices.{name}"), list));
    }
}

/// Remembers them.
#[derive(Default)]
pub struct Options {
    /// Nowhere in tests and proofs.
    kept: Option<Kept>,
    first: Value,
    seen: u32,
    due: Option<Instant>,
}

impl Options {
    /// Puts what was kept in the data.
    pub fn open(kept: Option<Kept>, stage: &mut Stage) -> Self {
        let rules = Rules::read();
        if let Some(kept) = kept.as_ref().and_then(|kept| kept.read(OPTIONS)) {
            let mut options = stage.value(OPTIONS);
            Rules::mix(&mut options, &kept, Some(&rules.limits), Some(&rules.choices));
            button_bar::complete(&mut options, &rules.options);
            stage.change(OPTIONS, options);
        }
        Self { kept, first: rules.options, seen: stage.option_changes, due: None }
    }

    pub fn update(&mut self, now: Instant, stage: &Stage) {
        if self.seen != stage.option_changes {
            self.seen = stage.option_changes;
            self.due = Some(now + REST);
        }
        if self.due.is_some_and(|due| due <= now) {
            self.save(stage);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.due
    }

    /// Also when the client closes before the time of it.
    pub fn save(&mut self, stage: &Stage) {
        if self.due.take().is_some()
            && let Some(kept) = &self.kept
            && let Err(error) = kept.keep(OPTIONS, changed(&stage.value(OPTIONS), &self.first))
        {
            eprintln!("the options could not be saved: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests;
