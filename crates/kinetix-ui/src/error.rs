// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::fmt;
use std::sync::Arc;

/// A mistake in a file of the interface, with the place to correct it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiError {
    pub file: Arc<str>,
    pub line: u32,
    pub message: String,
}

impl UiError {
    pub fn new(file: &Arc<str>, line: u32, message: impl Into<String>) -> Self {
        Self { file: file.clone(), line, message: message.into() }
    }
}

impl fmt::Display for UiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for UiError {}

/// "unknown tag 'buton', did you mean 'button'?"
pub fn unknown<'a>(kind: &str, name: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    let closest = known.into_iter().map(|known| (distance(name, known), known)).min();
    match closest {
        Some((steps, known)) if steps <= 1 + name.len() / 4 => {
            format!("unknown {kind} '{name}', did you mean '{known}'?")
        }
        _ => format!("unknown {kind} '{name}'"),
    }
}

/// How many letters must be added, removed or changed to turn one word into the other.
fn distance(from: &str, to: &str) -> usize {
    let to: Vec<char> = to.chars().collect();
    let mut row: Vec<usize> = (0..=to.len()).collect();
    for (line, letter) in from.chars().enumerate() {
        let mut next = vec![line + 1];
        for ((column, other), window) in to.iter().enumerate().zip(row.windows(2)) {
            let &[diagonal, above] = window else { continue };
            let left = next.get(column).copied().unwrap_or(usize::MAX - 1);
            next.push((diagonal + usize::from(letter != *other)).min(above + 1).min(left + 1));
        }
        row = next;
    }
    row.last().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_only_what_is_close() {
        assert_eq!(unknown("tag", "buton", ["box", "button"]), "unknown tag 'buton', did you mean 'button'?");
        assert_eq!(unknown("tag", "marquee", ["box", "button"]), "unknown tag 'marquee'");
    }
}
