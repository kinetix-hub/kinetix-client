// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What goes between `{` and `}` in the markup: paths, texts, `==`, `!`, `+` and a few functions. Anything longer
//! belongs in the script of the window.

use crate::locale::Locale;
use crate::value::{Store, Value};

/// Deeper than any real use; a file must not be able to exhaust the stack.
const DEEPEST: usize = 32;
pub const FUNCTIONS: [&str; 4] = ["tr", "number", "server", "percent"];

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Literal(Value),
    Path(String),
    Not(Box<Expression>),
    Join(Vec<Expression>),
    Equal(Box<Expression>, Box<Expression>),
    /// Text of the language in use, with the values that go inside it.
    Translate(Box<Expression>, Vec<(String, Expression)>),
    /// A number written as the language does: 1,234 or 1.234.
    Number(Box<Expression>),
    /// What the server said, in the language in use.
    Server(Box<Expression>),
    /// How far a number is between two others, from 0 to 100.
    Percent(Box<[Expression; 3]>),
}

/// What the names mean where an expression was written.
pub type Scope = Vec<(String, Expression)>;

impl Expression {
    /// A whole attribute: text with `{...}` in the middle, or one expression that keeps its type.
    pub fn attribute(text: &str) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            let (before, inside) = rest.split_at(start);
            if !before.is_empty() {
                parts.push(Self::Literal(Value::Text(before.to_owned())));
            }
            let end = inside.find('}').ok_or("'{' without its '}'")?;
            let code = inside.get(1..end).unwrap_or_default();
            parts.push(Parser { rest: code, depth: 0 }.whole().map_err(|reason| format!("in '{{{code}}}': {reason}"))?);
            rest = inside.get(end + 1..).unwrap_or_default();
        }
        if !rest.is_empty() || parts.is_empty() {
            parts.push(Self::Literal(Value::Text(rest.to_owned())));
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Self::Join(parts) })
    }

    /// Replaces the names of the scope by what they stand for.
    pub fn resolve(&self, scope: &Scope) -> Result<Self, String> {
        let boxed = |inner: &Self| inner.resolve(scope).map(Box::new);
        Ok(match self {
            Self::Literal(value) => Self::Literal(value.clone()),
            Self::Path(path) => {
                let (name, rest) = path.split_once('.').unwrap_or((path, ""));
                match scope.iter().rev().find(|(known, _)| known == name) {
                    None => self.clone(),
                    Some((_, meaning)) if rest.is_empty() => meaning.clone(),
                    Some((_, Self::Path(base))) => Self::Path(format!("{base}.{rest}")),
                    Some(_) => {
                        return Err(format!("'{name}' has no parts, so '{path}' does not exist"));
                    }
                }
            }
            Self::Not(inner) => Self::Not(boxed(inner)?),
            Self::Number(inner) => Self::Number(boxed(inner)?),
            Self::Server(inner) => Self::Server(boxed(inner)?),
            Self::Percent(parts) => {
                let [value, from, to] = &**parts;
                Self::Percent(Box::new([value.resolve(scope)?, from.resolve(scope)?, to.resolve(scope)?]))
            }
            Self::Equal(left, right) => Self::Equal(boxed(left)?, boxed(right)?),
            Self::Join(parts) => Self::Join(parts.iter().map(|part| part.resolve(scope)).collect::<Result<_, _>>()?),
            Self::Translate(key, values) => Self::Translate(
                boxed(key)?,
                values
                    .iter()
                    .map(|(name, value)| Ok((name.clone(), value.resolve(scope)?)))
                    .collect::<Result<_, String>>()?,
            ),
        })
    }

    pub fn evaluate(&self, store: &Store, locale: &Locale) -> Value {
        match self {
            Self::Literal(value) => value.clone(),
            Self::Path(path) => store.get(path).cloned().unwrap_or_default(),
            Self::Not(inner) => Value::Bool(!inner.evaluate(store, locale).is_true()),
            Self::Equal(left, right) => Value::Bool(left.evaluate(store, locale) == right.evaluate(store, locale)),
            Self::Join(parts) => {
                Value::Text(parts.iter().map(|part| part.evaluate(store, locale).to_string()).collect())
            }
            Self::Number(inner) => match inner.evaluate(store, locale) {
                Value::Number(number) => Value::Text(locale.number(number)),
                other => other,
            },
            Self::Server(inner) => match inner.evaluate(store, locale) {
                Value::Text(text) => Value::Text(locale.server_text(&text)),
                other => other,
            },
            Self::Percent(parts) => match parts.each_ref().map(|part| part.evaluate(store, locale).number()) {
                [Some(value), Some(from), Some(to)] if from < to => {
                    Value::Number(((value - from) / (to - from) * 100.0).clamp(0.0, 100.0))
                }
                _ => Value::Number(0.0),
            },
            Self::Translate(key, values) => {
                let values: Vec<_> =
                    values.iter().map(|(name, value)| (name.as_str(), value.evaluate(store, locale))).collect();
                Value::Text(locale.text(&key.evaluate(store, locale).to_string(), &values))
            }
        }
    }

    /// Changes each path, or fails with the first that cannot be used.
    pub fn change_paths(&mut self, change: &mut impl FnMut(&mut String) -> Result<(), String>) -> Result<(), String> {
        match self {
            Self::Literal(_) => Ok(()),
            Self::Path(path) => change(path),
            Self::Not(inner) | Self::Number(inner) | Self::Server(inner) => inner.change_paths(change),
            Self::Equal(left, right) => {
                left.change_paths(change)?;
                right.change_paths(change)
            }
            Self::Join(parts) => parts.iter_mut().try_for_each(|part| part.change_paths(change)),
            Self::Percent(parts) => parts.iter_mut().try_for_each(|part| part.change_paths(change)),
            Self::Translate(key, values) => {
                key.change_paths(change)?;
                values.iter_mut().try_for_each(|(_, value)| value.change_paths(change))
            }
        }
    }

    /// Calls `visit` with each path the result depends on.
    pub fn paths(&self, visit: &mut impl FnMut(&str)) {
        match self {
            Self::Literal(_) => {}
            Self::Path(path) => visit(path),
            Self::Not(inner) | Self::Number(inner) | Self::Server(inner) => inner.paths(visit),
            Self::Equal(left, right) => {
                left.paths(visit);
                right.paths(visit);
            }
            Self::Join(parts) => parts.iter().for_each(|part| part.paths(visit)),
            Self::Percent(parts) => parts.iter().for_each(|part| part.paths(visit)),
            Self::Translate(key, values) => {
                key.paths(visit);
                values.iter().for_each(|(_, value)| value.paths(visit));
            }
        }
    }

    /// Whether a part of it has no value, such as an optional one that was not given.
    pub fn lacks_data(&self, store: &Store) -> bool {
        match self {
            Self::Literal(value) => *value == Value::Nil,
            Self::Path(path) => store.get(path).is_none_or(|value| *value == Value::Nil),
            Self::Join(parts) => parts.iter().any(|part| part.lacks_data(store)),
            Self::Percent(parts) => parts.iter().any(|part| part.lacks_data(store)),
            Self::Number(inner) | Self::Server(inner) => inner.lacks_data(store),
            Self::Not(_) | Self::Equal(..) | Self::Translate(..) => false,
        }
    }

    /// Calls `visit` with each text key written in full.
    pub fn text_keys(&self, visit: &mut impl FnMut(&str)) {
        match self {
            Self::Translate(key, values) => {
                if let Self::Literal(Value::Text(key)) = key.as_ref() {
                    visit(key);
                }
                values.iter().for_each(|(_, value)| value.text_keys(visit));
            }
            Self::Join(parts) => parts.iter().for_each(|part| part.text_keys(visit)),
            Self::Percent(parts) => parts.iter().for_each(|part| part.text_keys(visit)),
            Self::Not(inner) | Self::Number(inner) | Self::Server(inner) => inner.text_keys(visit),
            Self::Equal(left, right) => {
                left.text_keys(visit);
                right.text_keys(visit);
            }
            Self::Literal(_) | Self::Path(_) => {}
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
    depth: usize,
}

impl Parser<'_> {
    fn whole(mut self) -> Result<Expression, String> {
        let expression = self.equality()?;
        self.rest = self.rest.trim_start();
        if self.rest.is_empty() { Ok(expression) } else { Err(format!("did not expect '{}'", self.rest)) }
    }

    fn take(&mut self, symbol: &str) -> bool {
        let trimmed = self.rest.trim_start();
        let found = trimmed.strip_prefix(symbol);
        self.rest = found.unwrap_or(trimmed);
        found.is_some()
    }

    fn equality(&mut self) -> Result<Expression, String> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("too many parts inside each other".into());
        }
        let left = self.sum()?;
        let expression = if self.take("==") { Expression::Equal(Box::new(left), Box::new(self.sum()?)) } else { left };
        self.depth -= 1;
        Ok(expression)
    }

    fn sum(&mut self) -> Result<Expression, String> {
        let mut parts = vec![self.term()?];
        while self.take("+") {
            parts.push(self.term()?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Expression::Join(parts) })
    }

    fn term(&mut self) -> Result<Expression, String> {
        let mut negations = 0;
        while self.take("!") {
            negations += 1;
        }
        let mut term = self.plain()?;
        if negations > 0 {
            term = Expression::Not(Box::new(term));
            if negations % 2 == 0 {
                term = Expression::Not(Box::new(term));
            }
        }
        Ok(term)
    }

    fn plain(&mut self) -> Result<Expression, String> {
        if self.take("'") {
            let end = self.rest.find('\'').ok_or("text without its closing '")?;
            let (text, rest) = self.rest.split_at(end);
            self.rest = rest.get(1..).unwrap_or_default();
            return Ok(Expression::Literal(Value::Text(text.to_owned())));
        }
        if self.take("(") {
            let inside = self.equality()?;
            return if self.take(")") { Ok(inside) } else { Err("'(' without its ')'".into()) };
        }
        let name = self.word();
        if name.is_empty() {
            return Err(if self.rest.is_empty() {
                "something is missing at the end".into()
            } else {
                format!("did not expect '{}'", self.rest)
            });
        }
        if self.take("(") {
            return self.call(&name);
        }
        Ok(match name.as_str() {
            "true" => Expression::Literal(Value::Bool(true)),
            "false" => Expression::Literal(Value::Bool(false)),
            _ => match name.parse() {
                Ok(number) => Expression::Literal(Value::Number(number)),
                Err(_) => Expression::Path(name),
            },
        })
    }

    fn word(&mut self) -> String {
        let end = self
            .rest
            .find(|letter: char| !(letter.is_alphanumeric() || matches!(letter, '_' | '.' | '-' | '$')))
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word.to_owned()
    }

    fn call(&mut self, name: &str) -> Result<Expression, String> {
        let first = Box::new(self.equality()?);
        let mut values = Vec::new();
        while self.take(",") {
            self.rest = self.rest.trim_start();
            let name = self.word();
            if name.is_empty() || !self.take(":") {
                return Err("after the key, write 'name: value'".into());
            }
            values.push((name, self.equality()?));
        }
        if !self.take(")") {
            return Err("'(' without its ')'".into());
        }
        match name {
            "tr" => Ok(Expression::Translate(first, values)),
            "number" if values.is_empty() => Ok(Expression::Number(first)),
            "server" if values.is_empty() => Ok(Expression::Server(first)),
            "percent" => match <[(String, Expression); 2]>::try_from(values) {
                Ok([(from, least), (to, most)]) if from == "from" && to == "to" => {
                    Ok(Expression::Percent(Box::new([*first, least, most])))
                }
                _ => Err("write 'percent(value, from: 0, to: 10)'".into()),
            },
            "number" | "server" => Err(format!("{name}() takes one value")),
            _ => Err(crate::error::unknown("function", name, FUNCTIONS)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(text: &str) -> Value {
        let mut store = Store::default();
        store.set("player.name", Value::Text("Ana".into()));
        store.set("player.level", Value::Number(120.0));
        Expression::attribute(text).unwrap().evaluate(&store, &Locale::default())
    }

    #[test]
    fn an_attribute_mixes_text_and_values() {
        assert_eq!(show("Hi {player.name}, {player.level}!"), Value::Text("Hi Ana, 120!".into()));
        assert_eq!(show("{player.level}"), Value::Number(120.0));
        assert_eq!(show("{player.name == 'Ana'}"), Value::Bool(true));
        assert_eq!(show("{!player.name}"), Value::Bool(false));
        assert_eq!(show("{!(player.name == 'Eva')}"), Value::Bool(true));
        assert_eq!(show("{'a' + player.level + 'b'}"), Value::Text("a120b".into()));
        assert_eq!(show("{nothing.here}"), Value::Nil);
        for (text, expected) in [
            ("{percent(player.level, from: 100, to: 200)}", 20.0),
            ("{percent(player.level, from: 0, to: 100)}", 100.0),
            ("{percent(player.level, from: 5, to: 5)}", 0.0),
            ("{percent(player.name, from: 0, to: 100)}", 0.0),
        ] {
            assert_eq!(show(text), Value::Number(expected), "{text}");
        }
        assert_eq!(show(""), Value::Text(String::new()));
    }

    #[test]
    fn mistakes_are_explained() {
        let mistake = |text: &str| Expression::attribute(text).unwrap_err();
        assert!(mistake("{a").contains("without its '}'"));
        assert!(mistake("{a b}").contains("did not expect 'b'"));
        assert!(mistake("{numbr(a)}").contains("did you mean 'number'"));
        assert!(mistake("{percent(a, to: 5)}").contains("write 'percent"));
        assert!(mistake("{'a}").contains("closing"));
        assert!(mistake("{}").contains("missing"));
        assert!(mistake(&format!("{{{}", "tr(".repeat(100_000))).contains("without"));
        assert!(mistake(&format!("{{{}}}", "tr(".repeat(100_000))).contains("inside each other"));
    }

    #[test]
    fn names_of_the_scope_become_paths() {
        let scope = vec![("skill".to_owned(), Expression::Path("player.skills.3".into()))];
        let resolved = Expression::attribute("{skill.name}").unwrap().resolve(&scope).unwrap();
        assert_eq!(resolved, Expression::Path("player.skills.3.name".into()));
        let scope = vec![("size".to_owned(), Expression::Literal(Value::Number(1.0)))];
        assert!(Expression::attribute("{size.x}").unwrap().resolve(&scope).is_err());
    }
}
