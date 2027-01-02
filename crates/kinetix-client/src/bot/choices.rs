// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player chose for the bot: how it begins, as the windows change it and as it is kept.

pub mod combat;
pub mod healing;
pub mod hunt;
pub mod routine;
pub mod supplies;

use kinetix_bot::{Combat, Healing, Hunt, Limit, Routine, SpellRow};
use kinetix_ui::Value;
use toml::Value as Kind;

/// Changes when what is kept would be read as something else.
const FORMAT: i64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub healing: Healing,
    pub combat: Combat,
    pub hunt: Hunt,
    /// The name of the one that is hunted on.
    pub route: String,
    pub routine: Routine,
}

/// The rows of a part, with their names.
type Rows = Vec<(&'static str, Value)>;

impl Choices {
    /// As it begins, with everything off.
    pub fn first() -> Self {
        Self {
            healing: healing::first(),
            combat: combat::first(),
            hunt: hunt::first(),
            route: String::new(),
            routine: routine::first(),
        }
    }

    /// What was kept, or the beginning when it is of a format that is not known here.
    pub fn open(kept: Option<Kind>) -> Self {
        let is_known = |kept: &Kind| kept.get("format").and_then(Kind::as_integer) == Some(FORMAT);
        kept.filter(is_known).map_or_else(Self::first, |kept| Self::read(&kept.into()))
    }

    /// Anything can be there: the file is of the player, and a field is empty while it is written. What is not
    /// understood is as in the beginning.
    pub fn read(value: &Value) -> Self {
        let (hunt, route) = hunt::read(Given(value));
        let routine = routine::read(Given(value));
        Self { healing: healing::read(Given(value)), combat: combat::read(Given(value)), hunt, route, routine }
    }

    pub fn kept(&self, has_agreed: bool) -> Kind {
        let mut kept = toml::Table::new();
        kept.insert("format".into(), FORMAT.into());
        kept.insert("agreed".into(), has_agreed.into());
        if let Value::Map(rows) = self.value() {
            kept.extend(rows.into_iter().map(|(name, row)| (name, written(row))));
        }
        Kind::Table(kept)
    }

    /// As the windows have it.
    pub fn value(&self) -> Value {
        Value::map(
            [
                healing::rows(&self.healing),
                combat::rows(&self.combat),
                hunt::rows(&self.hunt, &self.route),
                supplies::rows(&self.hunt.supplies),
                routine::rows(&self.routine),
            ]
            .concat(),
        )
    }

    /// Something of it is on.
    pub fn is_on(&self) -> bool {
        self.healing.is_on() || self.combat.is_on() || self.hunt.is_on || self.routine.is_on()
    }
}

pub fn has_agreed(kept: Option<&Kind>) -> bool {
    kept.and_then(|kept| kept.get("agreed")?.as_bool()).unwrap_or(false)
}

fn written(value: Value) -> Kind {
    match value {
        Value::Bool(value) => value.into(),
        Value::Number(number) => (number as i64).into(),
        Value::Text(text) => text.into(),
        Value::Map(map) => Kind::Table(map.into_iter().map(|(name, value)| (name, written(value))).collect()),
        // There is none of these here.
        Value::Nil | Value::List(_) => Kind::Boolean(false),
    }
}

fn limit(limit: Limit) -> Rows {
    vec![("on", limit.is_on.into()), ("below", u32::from(limit.below).into())]
}

/// Zero for none, so that what was chosen can also be taken away.
fn choice(id: Option<u16>) -> (&'static str, Value) {
    ("choice", u32::from(id.unwrap_or_default()).into())
}

fn spell(row: &SpellRow) -> Rows {
    [limit(row.limit), vec![choice(row.spell)]].concat()
}

/// What is asked of a row by its name, whatever is there.
#[derive(Clone, Copy)]
pub struct Given<'a>(&'a Value);

impl Given<'_> {
    fn of(self, row: &str, name: &str) -> Value {
        match self.0 {
            Value::Map(rows) => match rows.get(row) {
                Some(Value::Map(row)) => row.get(name).cloned().unwrap_or_default(),
                _ => Value::Nil,
            },
            _ => Value::Nil,
        }
    }

    fn is_on(self, row: &str, name: &str) -> bool {
        self.of(row, name) == Value::Bool(true)
    }

    fn number(self, row: &str, name: &str, least: f64, most: f64) -> Option<f64> {
        let number = match self.of(row, name) {
            Value::Text(text) => text.trim().parse().ok(),
            other => other.number(),
        };
        number.filter(|number: &f64| number.is_finite()).map(|number| number.clamp(least, most))
    }

    fn word(self, row: &str, name: &str) -> String {
        match self.of(row, name) {
            Value::Text(text) => text,
            _ => String::new(),
        }
    }

    fn choice(self, row: &str) -> Option<u16> {
        self.number(row, "choice", 0.0, u16::MAX.into()).map(|id| id as u16).filter(|id| *id > 0)
    }

    fn limit(self, row: &str, first: Limit) -> Limit {
        Limit {
            is_on: self.is_on(row, "on"),
            below: self.number(row, "below", 1.0, 99.0).map_or(first.below, |below| below as u8),
        }
    }

    fn spell(self, row: &str, first: &SpellRow) -> SpellRow {
        SpellRow { limit: self.limit(row, first.limit), spell: self.choice(row) }
    }
}
