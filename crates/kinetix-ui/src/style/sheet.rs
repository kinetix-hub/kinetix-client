// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::sync::Arc;

use super::selector::{Matched, Selector};
use super::token::Variables;
use super::{Setter, Style, declaration};
use crate::UiError;

/// `@container (max-width: 200px)`: the rule only counts while the window has this width.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Widths {
    least: f32,
    most: f32,
}

/// Where a rule is and what it says, for who wants to know why an element looks as it does.
#[derive(Debug)]
pub struct Origin {
    pub file: Arc<str>,
    pub line: u32,
    /// Property, value and line.
    pub values: Vec<Line>,
}

#[derive(Clone)]
struct Rule {
    origin: Arc<Origin>,
    selector: Selector,
    window: Option<Arc<str>>,
    widths: Option<Widths>,
    setters: Arc<[Setter]>,
}

/// Property, value and where they were written.
type Line = (String, String, u32);

/// A rule whose values were not read yet, because the variables may be in a later file.
#[derive(Clone)]
struct Draft {
    selectors: Vec<Selector>,
    window: Option<Arc<str>>,
    widths: Option<Widths>,
    origin: Arc<Origin>,
}

/// Every rule of the interface, the strongest last.
#[derive(Default, Clone)]
pub struct Sheet {
    drafts: Vec<Draft>,
    rules: Vec<Rule>,
    by_key: HashMap<String, Vec<usize>>,
    for_all: Vec<usize>,
    pub variables: Variables,
}

impl std::fmt::Debug for Sheet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Sheet({} rules)", self.rules.len())
    }
}

impl Sheet {
    pub fn add(&mut self, file: &Arc<str>, source: &str, window: Option<&str>, errors: &mut Vec<UiError>) {
        let source = without_comments(source);
        let mut reader = Reader { rest: &source, line: 1 };
        if let Err((line, reason)) = self.read_block(&mut reader, file, window.map(Arc::from), None) {
            errors.push(UiError::new(file, line, reason));
        }
    }

    fn read_block(
        &mut self,
        reader: &mut Reader<'_>,
        file: &Arc<str>,
        window: Option<Arc<str>>,
        widths: Option<Widths>,
    ) -> Result<(), (u32, String)> {
        loop {
            reader.skip_space();
            if reader.rest.is_empty() {
                return if widths.is_none() { Ok(()) } else { Err((reader.line, "'{' without its '}'".into())) };
            }
            if widths.is_some() && reader.take('}') {
                return Ok(());
            }
            let line = reader.line;
            let header = reader.until('{').ok_or((line, "expected a '{'".to_owned()))?.trim();
            if let Some(condition) = header.strip_prefix("@container") {
                if widths.is_some() {
                    return Err((line, "@container inside another".into()));
                }
                let inner = container(condition).map_err(|reason| (line, reason))?;
                self.read_block(reader, file, window.clone(), Some(inner))?;
                continue;
            }
            if header.starts_with('@') {
                return Err((line, format!("'{header}' is not supported, only @container")));
            }
            let body_line = reader.line;
            let body = reader.until('}').ok_or((line, "'{' without its '}'".to_owned()))?;
            let values = declarations(body, body_line)?;
            if header == ":root" && window.is_some() {
                return Err((line, "variables are for every window, so they are written in the foundation".into()));
            }
            if header == ":root" {
                self.variables.extend(values.into_iter().map(|(name, value, _)| (name, value)));
                continue;
            }
            let selectors = header.split(',').map(Selector::parse).collect::<Result<_, _>>();
            let selectors = selectors.map_err(|reason| (line, reason))?;
            let origin = Arc::new(Origin { file: file.clone(), line, values });
            self.drafts.push(Draft { selectors, window: window.clone(), widths, origin });
        }
    }

    /// Reads the values, now that every variable is known, and orders the rules.
    pub fn finish(&mut self, errors: &mut Vec<UiError>) {
        for draft in std::mem::take(&mut self.drafts) {
            let mut setters = Vec::new();
            for (name, value, line) in &draft.origin.values {
                match declaration(name, value, &self.variables) {
                    Ok(setter) => setters.push(setter),
                    Err(reason) => errors.push(UiError::new(&draft.origin.file, *line, reason)),
                }
            }
            let setters: Arc<[Setter]> = setters.into();
            self.rules.extend(draft.selectors.into_iter().map(|selector| Rule {
                selector,
                origin: draft.origin.clone(),
                window: draft.window.clone(),
                widths: draft.widths,
                setters: setters.clone(),
            }));
        }
        self.by_key.clear();
        self.for_all.clear();
        self.rules.sort_by_key(|rule| rule.selector.weight);
        for (index, rule) in self.rules.iter().enumerate() {
            match rule.selector.key() {
                Some(key) => self.by_key.entry(key.to_owned()).or_default().push(index),
                None => self.for_all.push(index),
            }
        }
    }

    /// Applies to the style every rule that matches the element.
    pub fn apply<'a>(
        &self,
        element: impl Matched,
        words: impl Iterator<Item = &'a str>,
        window: &str,
        width: f32,
        style: &mut Style,
    ) {
        for rule in self.matching(element, words, window, width) {
            rule.setters.iter().for_each(|setter| setter(style));
        }
    }

    /// What gives an element its look, the weakest first.
    pub fn origins<'a>(
        &self,
        element: impl Matched,
        words: impl Iterator<Item = &'a str>,
        window: &str,
        width: f32,
    ) -> Vec<(&str, &Origin)> {
        let rules = self.matching(element, words, window, width);
        rules.map(|rule| (rule.selector.text.as_str(), &*rule.origin)).collect()
    }

    fn matching<'a>(
        &self,
        element: impl Matched,
        words: impl Iterator<Item = &'a str>,
        window: &str,
        width: f32,
    ) -> impl Iterator<Item = &Rule> {
        let mut candidates: Vec<usize> =
            words.filter_map(|word| self.by_key.get(word)).chain([&self.for_all]).flatten().copied().collect();
        candidates.sort_unstable();
        candidates.dedup();
        candidates.into_iter().filter_map(|index| self.rules.get(index)).filter(move |rule| {
            let counts = rule.window.as_deref().is_none_or(|name| name == window)
                && rule.widths.is_none_or(|widths| width >= widths.least && width <= widths.most);
            counts && rule.selector.matches(element)
        })
    }

    pub fn has_containers(&self) -> bool {
        self.rules.iter().any(|rule| rule.widths.is_some())
    }
}

struct Reader<'a> {
    rest: &'a str,
    line: u32,
}

impl<'a> Reader<'a> {
    fn advance(&mut self, bytes: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(bytes);
        self.line += taken.matches('\n').count() as u32;
        self.rest = rest;
        taken
    }

    fn skip_space(&mut self) {
        self.advance(self.rest.len() - self.rest.trim_start().len());
    }

    fn take(&mut self, symbol: char) -> bool {
        let found = self.rest.starts_with(symbol);
        if found {
            self.advance(symbol.len_utf8());
        }
        found
    }

    fn until(&mut self, symbol: char) -> Option<&'a str> {
        let end = self.rest.find(symbol)?;
        let taken = self.advance(end);
        self.advance(symbol.len_utf8());
        Some(taken)
    }
}

/// Keeps the line breaks, so that lines are still counted right.
fn without_comments(source: &str) -> String {
    let mut clean = String::with_capacity(source.len());
    let mut rest = source;
    while let Some((before, after)) = rest.split_once("/*") {
        clean.push_str(before);
        let (comment, after) = after.split_once("*/").unwrap_or((after, ""));
        clean.extend(comment.chars().filter(|letter| *letter == '\n'));
        rest = after;
    }
    clean + rest
}

fn declarations(body: &str, first_line: u32) -> Result<Vec<Line>, (u32, String)> {
    let mut line = first_line;
    let mut found = Vec::new();
    for part in body.split(';') {
        let blank = part.len() - part.trim_start().len();
        let own_line = line + part.get(..blank).unwrap_or_default().matches('\n').count() as u32;
        line += part.matches('\n').count() as u32;
        if part.trim().is_empty() {
            continue;
        }
        let (name, value) =
            part.split_once(':').ok_or((own_line, format!("expected 'name: value' in '{}'", part.trim())))?;
        found.push((name.trim().to_owned(), value.trim().to_owned(), own_line));
    }
    Ok(found)
}

fn container(condition: &str) -> Result<Widths, String> {
    let mut widths = Widths { least: 0.0, most: f32::INFINITY };
    for part in condition.split(" and ") {
        let part = part.trim().trim_start_matches('(').trim_end_matches(')');
        let read = part
            .split_once(':')
            .and_then(|(name, value)| Some((name.trim(), value.trim().strip_suffix("px")?.parse::<f32>().ok()?)));
        match read {
            Some(("min-width", width)) => widths.least = width,
            Some(("max-width", width)) => widths.most = width,
            _ => return Err(format!("'{part}' must be min-width or max-width in px")),
        }
    }
    Ok(widths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn errors(source: &str) -> Vec<String> {
        let mut sheet = Sheet::default();
        let mut errors = Vec::new();
        sheet.add(&"a.css".into(), source, None, &mut errors);
        sheet.finish(&mut errors);
        errors.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn mistakes_have_their_line() {
        assert!(
            errors("/* two\nlines */ a { color: #fff; }\n@container (max-width: 9px) { a { gap: 1px } }").is_empty()
        );
        assert_eq!(
            errors("a {\n  color: #fff;\n  colr: red;\n}"),
            ["a.css:3: unknown property 'colr', did you mean 'color'?"]
        );
        assert!(errors("a {\n  gap: }").first().unwrap().starts_with("a.css:2: gap: the value is missing"));
        assert!(errors("a { color: #fff;").first().unwrap().contains("without its '}'"));
        assert!(errors("@media print { }").first().unwrap().contains("not supported"));
        assert!(
            errors("a { background-tint: #ff0000; }").is_empty() && errors("a { background-tint: 5px; }").len() == 1
        );
        assert!(errors("a { background-grey: yes; }").is_empty() && errors("a { background-grey: 2; }").len() == 1);
        assert!(errors("a { background-scale: 2; }").is_empty() && errors("a { background-scale: 9; }").len() == 1);
        assert!(errors("a {} \n b }").first().unwrap().starts_with("a.css:2"));
    }
}
