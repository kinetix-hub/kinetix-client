// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A key with the ones that are held with it, and how it is written.

use std::fmt;

use winit::keyboard::KeyCode;

use crate::hands::Held;
use crate::keys;

/// A key with the ones held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: KeyCode,
}

/// How the keys that are not a letter, a digit or an F are called.
const NAMES: [(KeyCode, &str); 46] = [
    (KeyCode::Space, "Space"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Enter, "Return"),
    (KeyCode::Escape, "Esc"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::Insert, "Ins"),
    (KeyCode::Delete, "Del"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::PageUp, "PgUp"),
    (KeyCode::PageDown, "PgDown"),
    (KeyCode::ArrowUp, "Up"),
    (KeyCode::ArrowDown, "Down"),
    (KeyCode::ArrowLeft, "Left"),
    (KeyCode::ArrowRight, "Right"),
    (KeyCode::Pause, "Pause"),
    (KeyCode::ScrollLock, "ScrollLock"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
    (KeyCode::BracketLeft, "["),
    (KeyCode::BracketRight, "]"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Quote, "'"),
    (KeyCode::Backquote, "`"),
    (KeyCode::Backslash, "\\"),
    (KeyCode::IntlBackslash, "<"),
    (KeyCode::IntlRo, "Ro"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Numpad0, "Num+0"),
    (KeyCode::Numpad1, "Num+1"),
    (KeyCode::Numpad2, "Num+2"),
    (KeyCode::Numpad3, "Num+3"),
    (KeyCode::Numpad4, "Num+4"),
    (KeyCode::Numpad5, "Num+5"),
    (KeyCode::Numpad6, "Num+6"),
    (KeyCode::Numpad7, "Num+7"),
    (KeyCode::Numpad8, "Num+8"),
    (KeyCode::Numpad9, "Num+9"),
    (KeyCode::NumpadEnter, "Num+Enter"),
    (KeyCode::NumpadAdd, "Num++"),
    (KeyCode::NumpadSubtract, "Num+-"),
    (KeyCode::NumpadMultiply, "Num+*"),
    (KeyCode::NumpadDivide, "Num+/"),
    (KeyCode::NumpadDecimal, "Num+."),
];
const LETTERS: [KeyCode; 26] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];
const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];
const FUNCTIONS: [KeyCode; 12] = [
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
];
fn name_of(key: KeyCode) -> Option<String> {
    let at = |list: &[KeyCode]| list.iter().position(|&known| known == key);
    let letter = || at(&LETTERS).and_then(|place| ('A'..='Z').nth(place)).map(String::from);
    let digit = || at(&DIGITS).map(|digit| digit.to_string());
    let function = || at(&FUNCTIONS).map(|number| format!("F{}", number + 1));
    let other = || NAMES.iter().find(|(known, _)| *known == key).map(|(_, name)| (*name).to_owned());
    letter().or_else(digit).or_else(function).or_else(other)
}

fn named(name: &str) -> Option<KeyCode> {
    let all = LETTERS.iter().chain(&DIGITS).chain(&FUNCTIONS).copied().chain(NAMES.iter().map(|(key, _)| *key));
    all.into_iter().find(|&key| name_of(key).as_deref() == Some(name))
}

impl Combo {
    /// `None` for a key that has no name here, as the ones that are only held.
    pub fn new(key: KeyCode, held: Held) -> Option<Self> {
        name_of(key).map(|_| Self { ctrl: held.ctrl, alt: held.alt, shift: held.shift, key })
    }

    pub fn read(text: &str) -> Option<Self> {
        let mut held = Held::default();
        let mut rest = text;
        for (name, on) in [("Ctrl+", &mut held.ctrl), ("Alt+", &mut held.alt), ("Shift+", &mut held.shift)] {
            if let Some(after) = rest.strip_prefix(name) {
                (*on, rest) = (true, after);
            }
        }
        Self::new(named(rest)?, held)
    }

    /// As it is written over a button, where there is little room.
    // ASSUMED(15.40): the QML only says that there is a short name, and that its beginning is cut when it is long.
    pub fn short(self) -> String {
        self.to_string()
            .replace("Ctrl+", "^")
            .replace("Shift+", "\u{21e7}")
            .replace("Alt+", "Alt ")
            .replace("Num+", "N")
    }

    /// Nothing else can have it: it walks, or writing would not be possible without it.
    // ASSUMED(15.40): the QML only says that some keys "cannot be overwritten", not which ones.
    pub fn is_fixed(self, is_chat_on: bool) -> bool {
        let is_arrow =
            matches!(self.key, KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight);
        match self.key {
            // With Alt the arrows move the small map.
            key if keys::way(key).is_some() => !(is_arrow && self.alt && !self.ctrl && !self.shift),
            KeyCode::Backspace | KeyCode::Delete | KeyCode::Home | KeyCode::End => {
                is_chat_on && !self.ctrl && !self.alt
            }
            KeyCode::KeyV | KeyCode::KeyX => is_chat_on && self.ctrl && !self.alt,
            _ => false,
        }
    }

    /// Without another one held.
    pub fn is_single(self) -> bool {
        !self.ctrl && !self.alt && !self.shift
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                out.write_str(name)?;
            }
        }
        out.write_str(&name_of(self.key).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_name_that_leads_back_to_it() {
        let all = LETTERS.iter().chain(&DIGITS).chain(&FUNCTIONS).copied().chain(NAMES.iter().map(|(key, _)| *key));
        for key in all {
            for number in 0..8 {
                let combo = Combo { ctrl: number & 1 > 0, alt: number & 2 > 0, shift: number & 4 > 0, key };
                assert_eq!(Combo::read(&combo.to_string()), Some(combo), "{combo}");
            }
        }
        assert_eq!(Combo::new(KeyCode::ShiftLeft, Held::default()), None);
        assert!(["", "Ctrl+", "Shift+Ctrl+A", "a", "F13"].iter().all(|name| Combo::read(name).is_none()));
    }

    #[test]
    fn what_walks_and_what_writes_is_not_given_away() {
        let is_fixed = |text, on| Combo::read(text).unwrap().is_fixed(on);
        assert!(is_fixed("Up", false) && is_fixed("Num+7", true) && is_fixed("Ctrl+Left", false));
        assert!(!is_fixed("Alt+Up", true) && is_fixed("Alt+Num+8", true));
        assert!(is_fixed("Home", true) && !is_fixed("Home", false) && !is_fixed("Alt+Home", true));
        assert!(is_fixed("Ctrl+V", true) && !is_fixed("Ctrl+V", false) && !is_fixed("W", true));
        assert!(["Esc", "Return", "Tab", "Ctrl+L", "F1"].iter().all(|key| !is_fixed(key, true)));
    }
}
