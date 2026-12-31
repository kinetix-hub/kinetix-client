// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::UiError;
use crate::phrases::Phrases;
use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
enum Text {
    One(String),
    /// Different for one and for many.
    Counted {
        one: String,
        other: String,
    },
}

/// The texts of one language.
#[derive(Debug, Clone, Default)]
pub struct Locale {
    texts: BTreeMap<String, Text>,
    /// Used for what this language does not have.
    base: Option<Arc<Locale>>,
    /// What the server says.
    phrases: Phrases,
}

impl Locale {
    pub(crate) fn with_base(mut self, base: Arc<Self>) -> Self {
        self.base = Some(base);
        self
    }

    /// Adds a file: `title = "Skills"` in `skills.toml` becomes `skills.title`.
    pub(crate) fn add(&mut self, area: &str, file: &Arc<str>, source: &str) -> Result<(), UiError> {
        self.add_table(area, file, read(file, source)?)
    }

    /// Adds a file of `server/`, with sentences in English and how they are in this language.
    pub(crate) fn add_phrases(&mut self, file: &Arc<str>, source: &str) -> Result<(), UiError> {
        self.phrases.add(read(file, source)?).map_err(|reason| UiError::new(file, 0, reason))
    }

    /// What the server said, in this language.
    pub fn server_text(&self, text: &str) -> String {
        self.phrases.translate(text, &|digits| {
            let plain = digits.replace(',', "");
            let is_whole = plain.len() <= 15 && plain.bytes().all(|digit| digit.is_ascii_digit());
            plain.parse().ok().filter(|_| is_whole).map_or_else(|| digits.to_owned(), |number| self.number(number))
        })
    }

    /// The names of all the languages, as `language.pt`, that every language can show.
    pub(crate) fn names(names: impl Iterator<Item = (String, String)>) -> Self {
        let texts = names.map(|(language, name)| (format!("language.{language}"), Text::One(name)));
        Self { texts: texts.collect(), ..Self::default() }
    }

    /// How it calls itself, and how much of it is ready when something is missing.
    pub(crate) fn name(&self, language: &str, base: &Self) -> String {
        let own = match self.texts.get("common.language") {
            Some(Text::One(name)) => name.as_str(),
            _ => language,
        };
        let ready = base.texts.keys().filter(|key| self.texts.contains_key(*key)).count();
        if ready >= base.texts.len() { own.to_owned() } else { format!("{own} ({} %)", ready * 100 / base.texts.len()) }
    }

    fn add_table(&mut self, area: &str, file: &Arc<str>, table: toml::Table) -> Result<(), UiError> {
        for (name, value) in table {
            let key = format!("{area}.{name}");
            match value {
                toml::Value::String(text) => {
                    self.texts.insert(key, Text::One(text));
                }
                toml::Value::Table(inner) => match (inner.get("one"), inner.get("other")) {
                    (Some(toml::Value::String(one)), Some(toml::Value::String(other))) => {
                        self.texts.insert(key, Text::Counted { one: one.clone(), other: other.clone() });
                    }
                    _ => self.add_table(&key, file, inner)?,
                },
                _ => return Err(UiError::new(file, 1, format!("'{name}' must be a text"))),
            }
        }
        Ok(())
    }

    fn find(&self, key: &str) -> Option<&Text> {
        self.texts.get(key).or_else(|| self.base.as_ref()?.find(key))
    }

    /// The text with its `{name}` replaced. A key without text shows itself, so the mistake is seen.
    pub fn text(&self, key: &str, values: &[(&str, Value)]) -> String {
        let count = values.iter().find(|(name, _)| *name == "count").and_then(|(_, value)| value.number());
        let mut text = match self.find(key) {
            Some(Text::One(text)) => text.clone(),
            Some(Text::Counted { one, other }) => if count == Some(1.0) { one } else { other }.clone(),
            None => return key.to_owned(),
        };
        for (name, value) in values {
            let shown = value.number().map_or_else(|| value.to_string(), |number| self.number(number));
            text = text.replace(&format!("{{{name}}}"), &shown);
        }
        text
    }

    pub fn number(&self, number: f64) -> String {
        let separator = |key, default: &str| match self.find(key) {
            Some(Text::One(text)) => text.clone(),
            _ => default.to_owned(),
        };
        let plain = number.abs().to_string();
        let (whole, fraction) = plain.split_once('.').unwrap_or((&plain, ""));
        let mut shown = String::new();
        if number < 0.0 {
            shown.push('-');
        }
        let thousands = separator("common.number.thousands", ",");
        for (index, digit) in whole.chars().enumerate() {
            if index > 0 && (whole.len() - index).is_multiple_of(3) {
                shown.push_str(&thousands);
            }
            shown.push(digit);
        }
        if !fraction.is_empty() {
            shown.push_str(&separator("common.number.decimal", "."));
            shown.push_str(fraction);
        }
        shown
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.find(key).is_some()
    }

    /// What this language lacks or has different from the base one: missing texts, texts too many, other `{values}`.
    pub fn differences(&self, base: &Self) -> Vec<String> {
        let mut found = Vec::new();
        for (key, text) in &base.texts {
            match self.texts.get(key) {
                None => found.push(format!("{key}: not translated")),
                Some(own) if placeholders(own) != placeholders(text) => {
                    found.push(format!("{key}: the values between braces are different"));
                }
                Some(_) => {}
            }
        }
        found.extend(
            self.texts
                .keys()
                .filter(|key| !base.texts.contains_key(*key))
                .map(|key| format!("{key}: does not exist in the base language")),
        );
        found
    }
}

fn read(file: &Arc<str>, source: &str) -> Result<toml::Table, UiError> {
    toml::from_str(source).map_err(|error| {
        let start = error.span().map_or(0, |span| span.start);
        let line = source.get(..start).map_or(1, |before| before.matches('\n').count() + 1);
        UiError::new(file, line as u32, error.message())
    })
}

fn placeholders(text: &Text) -> Vec<&str> {
    let text = match text {
        Text::One(text) | Text::Counted { other: text, .. } => text,
    };
    let mut names: Vec<_> = text.split('{').skip(1).filter_map(|part| Some(part.split_once('}')?.0)).collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(source: &str) -> Locale {
        let mut locale = Locale::default();
        locale.add("market", &"market.toml".into(), source).unwrap();
        locale
    }

    #[test]
    fn plural_values_and_missing_texts() {
        let english =
            Arc::new(locale("offers = { one = '{count} offer', other = '{count} offers' }\ntitle = 'Market'"));
        let portuguese = locale("title = 'Mercado'").with_base(english.clone());
        let count = |number| [("count", Value::Number(number))];
        assert_eq!(english.text("market.offers", &count(1.0)), "1 offer");
        assert_eq!(english.text("market.offers", &count(1200.0)), "1,200 offers");
        assert_eq!(portuguese.text("market.title", &[]), "Mercado");
        assert_eq!(portuguese.text("market.offers", &count(2.0)), "2 offers");
        assert_eq!(portuguese.text("market.nothing", &[]), "market.nothing");
        assert_eq!(portuguese.differences(&english), ["market.offers: not translated"]);
    }

    #[test]
    fn numbers_follow_the_language() {
        let mut locale = Locale::default();
        assert_eq!(locale.number(27_544_600.0), "27,544,600");
        locale.add("common", &"common.toml".into(), "number = { thousands = '.', decimal = ',' }").unwrap();
        assert_eq!(locale.number(-1234.5), "-1.234,5");
        assert_eq!(locale.number(120.0), "120");
    }
}
