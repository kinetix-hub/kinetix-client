// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::ops::{BitOr, BitOrAssign};

/// What is happening with an element now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State(u16);

impl State {
    pub const NONE: Self = Self(0);
    pub const HOVER: Self = Self(1);
    pub const ACTIVE: Self = Self(1 << 1);
    pub const DISABLED: Self = Self(1 << 2);
    pub const CHECKED: Self = Self(1 << 3);
    /// Receives what is typed.
    pub const FOCUS: Self = Self(1 << 4);
    /// The thing that the player carries would go into it.
    pub const RECEIVES: Self = Self(1 << 6);
    /// It would go into something inside this.
    pub const RECEIVES_INSIDE: Self = Self(1 << 7);
    /// A panel that just opened.
    pub const NEW: Self = Self(1 << 8);
    /// The second, the fourth and so on of a list.
    pub const EVEN: Self = Self(1 << 5);
    /// The last one that is seen of what it is in.
    pub const LAST: Self = Self(1 << 9);

    pub fn named(name: &str) -> Result<Self, String> {
        let state = STATES.iter().find(|(known, _)| *known == name).map(|(_, state)| *state);
        state.ok_or_else(|| crate::error::unknown("state", name, STATES.iter().map(|(name, _)| *name)))
    }

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn set(&mut self, other: Self, on: bool) {
        if on { self.0 |= other.0 } else { self.0 &= !other.0 }
    }
}

impl BitOr for State {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for State {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

pub const STATES: [(&str, State); 10] = [
    ("hover", State::HOVER),
    ("active", State::ACTIVE),
    ("disabled", State::DISABLED),
    ("checked", State::CHECKED),
    ("focus", State::FOCUS),
    ("even", State::EVEN),
    ("last", State::LAST),
    ("receives", State::RECEIVES),
    ("receives-inside", State::RECEIVES_INSIDE),
    ("new", State::NEW),
];

/// One element of a selector: `button.wide:hover`.
#[derive(Debug, Clone, Default, PartialEq)]
struct Part {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    state: State,
    /// Must be directly inside the previous part (`>`), not just somewhere inside it.
    direct: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    /// As it was written.
    pub text: String,
    parts: Vec<Part>,
    pub weight: u32,
}

/// What a selector asks of an element.
pub trait Matched: Copy {
    fn tag(&self) -> &str;
    fn id(&self) -> &str;
    fn has_class(&self, class: &str) -> bool;
    fn state(&self) -> State;
    fn parent(&self) -> Option<Self>;
}

impl Part {
    fn matches(&self, element: impl Matched) -> bool {
        self.tag.as_ref().is_none_or(|tag| tag == element.tag())
            && self.id.as_ref().is_none_or(|id| id == element.id())
            && element.state().has(self.state)
            && self.classes.iter().all(|class| element.has_class(class))
    }
}

impl Selector {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut parts: Vec<Part> = Vec::new();
        let mut direct = false;
        for word in text.replace('>', " > ").split_whitespace() {
            if word == ">" {
                direct = true;
                continue;
            }
            parts.push(Part { direct: direct && !parts.is_empty(), ..parse_part(word)? });
            direct = false;
        }
        if parts.is_empty() || direct {
            return Err(format!("'{text}' is not a selector"));
        }
        let weight = parts.iter().map(|part| {
            let states = STATES.iter().filter(|(_, state)| part.state.has(*state)).count();
            (u32::from(part.id.is_some()) << 16)
                + ((part.classes.len() + states) as u32 * 256)
                + u32::from(part.tag.is_some())
        });
        Ok(Self { text: text.split_whitespace().collect::<Vec<_>>().join(" "), weight: weight.sum(), parts })
    }

    pub fn matches(&self, element: impl Matched) -> bool {
        let Some((last, before)) = self.parts.split_last() else {
            return false;
        };
        last.matches(element) && ancestors_match(before, last.direct, element)
    }

    /// The word an element must have for the selector to be worth trying.
    pub fn key(&self) -> Option<&str> {
        let last = self.parts.last()?;
        last.classes.first().or(last.id.as_ref()).or(last.tag.as_ref()).map(String::as_str)
    }
}

fn ancestors_match(parts: &[Part], direct: bool, element: impl Matched) -> bool {
    let Some((last, before)) = parts.split_last() else {
        return true;
    };
    let mut above = element.parent();
    while let Some(candidate) = above {
        if last.matches(candidate) && ancestors_match(before, last.direct, candidate) {
            return true;
        }
        if direct {
            return false;
        }
        above = candidate.parent();
    }
    false
}

fn parse_part(word: &str) -> Result<Part, String> {
    let mut part = Part::default();
    let mut rest = word;
    while !rest.is_empty() {
        let kind = rest.chars().next().filter(|letter| matches!(letter, '.' | '#' | ':'));
        let name = if kind.is_some() { rest.get(1..).unwrap_or_default() } else { rest };
        let end = name.find(['.', '#', ':']).unwrap_or(name.len());
        let (name, after) = name.split_at(end);
        let valid = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
        if name.is_empty() || !(name == "*" || name.chars().all(valid)) {
            return Err(format!("'{word}' is not a selector"));
        }
        match kind {
            Some('.') => part.classes.push(name.to_owned()),
            Some('#') => part.id = Some(name.to_owned()),
            Some(_) => part.state |= State::named(name)?,
            None if name == "*" => {}
            None => part.tag = Some(name.to_owned()),
        }
        rest = after;
    }
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct Fake<'a>(&'a [(&'a str, &'a str, State)]);

    impl Matched for Fake<'_> {
        fn tag(&self) -> &str {
            self.0[0].0
        }
        fn id(&self) -> &str {
            ""
        }
        fn has_class(&self, class: &str) -> bool {
            self.0[0].1 == class
        }
        fn state(&self) -> State {
            self.0[0].2
        }
        fn parent(&self) -> Option<Self> {
            (self.0.len() > 1).then(|| Self(&self.0[1..]))
        }
    }

    #[test]
    fn matching_follows_the_parents() {
        let element =
            Fake(&[("label", "value", State::HOVER), ("row", "line", State::NONE), ("window", "", State::NONE)]);
        let matches = |text: &str| Selector::parse(text).unwrap().matches(element);
        assert!(matches("label") && matches(".value:hover") && matches("window .value") && matches(".line > label"));
        assert!(matches("window > .line label") && matches("*"));
        assert!(
            !matches("window > label") && !matches("label:active") && !matches("row") && !matches(".line .line label")
        );
        assert!(Selector::parse(".a").unwrap().weight > Selector::parse("window row label").unwrap().weight);
        assert!(
            Selector::parse("a >").is_err() && Selector::parse("a..b").is_err() && Selector::parse("a:hovr").is_err()
        );
    }
}
