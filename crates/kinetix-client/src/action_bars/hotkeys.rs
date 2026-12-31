// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which key does what each button of the bars does, with the chat on and with the chat off.

use std::collections::BTreeMap;
use std::fmt;

use toml::Value as Toml;
use winit::keyboard::KeyCode;

use super::board::Slot;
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
const NAMES: [(KeyCode, &str); 45] = [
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
/// What the client already does with Ctrl, in every way of the chat. They can be changed when the options have them.
const WITH_CTRL: [KeyCode; 12] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyE,
    KeyCode::KeyI,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyO,
    KeyCode::KeyQ,
    KeyCode::KeyT,
    KeyCode::KeyV,
    KeyCode::KeyX,
];

const WITH_ALT: [KeyCode; 7] =
    [KeyCode::End, KeyCode::Home, KeyCode::KeyD, KeyCode::KeyS, KeyCode::KeyW, KeyCode::PageDown, KeyCode::PageUp];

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

    /// The client itself uses it, and no button can have it.
    pub fn is_fixed(self, is_chat_on: bool) -> bool {
        let is_alone = !self.ctrl && !self.alt;
        match self.key {
            KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Tab => true,
            key if keys::way(key).is_some() => true,
            // Writing would not be possible. The official client lets it be, and explains it in a help.
            KeyCode::Backspace | KeyCode::Delete | KeyCode::Home | KeyCode::End if !self.alt => is_chat_on && is_alone,
            key if self.ctrl && !self.alt => WITH_CTRL.contains(&key),
            key if self.alt && !self.ctrl => WITH_ALT.contains(&key),
            key => is_alone && !self.shift && !is_chat_on && keys::letter_way(key).is_some(),
        }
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

/// The two ways are apart, because with the chat off the letters are free.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkeys {
    on: BTreeMap<Combo, Slot>,
    off: BTreeMap<Combo, Slot>,
}

/// F1 to F12 are the first twelve buttons, as in the official client.
impl Default for Hotkeys {
    fn default() -> Self {
        let first = (1..).zip(FUNCTIONS).map(|(button, key)| {
            let combo = Combo { ctrl: false, alt: false, shift: false, key };
            (combo, Slot::new(1, button))
        });
        let first: BTreeMap<_, _> = first.collect();
        Self { on: first.clone(), off: first }
    }
}

impl Hotkeys {
    fn way(&self, is_chat_on: bool) -> &BTreeMap<Combo, Slot> {
        if is_chat_on { &self.on } else { &self.off }
    }

    pub fn slot(&self, combo: Combo, is_chat_on: bool) -> Option<Slot> {
        self.way(is_chat_on).get(&combo).copied()
    }

    /// All the keys of a button.
    pub fn of(&self, slot: Slot, is_chat_on: bool) -> impl Iterator<Item = Combo> {
        self.way(is_chat_on).iter().filter(move |(_, own)| **own == slot).map(|(combo, _)| *combo)
    }

    /// Gives this key to a button in the place of the ones it had, or only takes them.
    pub fn give(&mut self, slot: Slot, combo: Option<Combo>, is_chat_on: bool) {
        let way = if is_chat_on { &mut self.on } else { &mut self.off };
        way.retain(|_, own| *own != slot);
        way.extend(combo.map(|combo| (combo, slot)));
    }

    pub fn read(kept: &Toml) -> Self {
        let way = |name: &str, is_chat_on: bool| {
            let keys = kept.get(name).and_then(Toml::as_table).into_iter().flatten();
            let keys = keys.filter_map(|(key, slot)| Some((Combo::read(key)?, Slot::read(slot.as_str()?)?)));
            keys.filter(|(combo, _)| !combo.is_fixed(is_chat_on)).collect()
        };
        Self { on: way("chat-on", true), off: way("chat-off", false) }
    }

    pub fn kept(&self) -> Toml {
        let way = |way: &BTreeMap<Combo, Slot>| {
            Toml::Table(way.iter().map(|(combo, slot)| (combo.to_string(), slot.to_string().into())).collect())
        };
        Toml::Table([("chat-on".into(), way(&self.on)), ("chat-off".into(), way(&self.off))].into_iter().collect())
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
    fn a_key_leads_to_one_button_in_each_way_of_the_chat() {
        let mut keys = Hotkeys::default();
        let combo = |text| Combo::read(text).unwrap();
        assert_eq!(keys.slot(combo("F12"), true), Some(Slot::new(1, 12)));
        assert_eq!(keys.slot(combo("Shift+F12"), true), None);
        keys.give(Slot::new(2, 5), Some(combo("F1")), true);
        assert_eq!(keys.slot(combo("F1"), true), Some(Slot::new(2, 5)));
        assert_eq!(keys.of(Slot::new(1, 1), true).count(), 0);
        assert_eq!(keys.slot(combo("F1"), false), Some(Slot::new(1, 1)));
        keys.give(Slot::new(2, 5), None, true);
        assert_eq!(keys.slot(combo("F1"), true), None);
        assert_eq!(Hotkeys::read(&keys.kept()), keys);
    }

    #[test]
    fn what_the_client_uses_is_not_given_away() {
        let is_fixed = |text, on| Combo::read(text).unwrap().is_fixed(on);
        assert!(is_fixed("Esc", true) && is_fixed("Up", false) && is_fixed("Ctrl+L", false));
        // The letters that walk are only free while they write.
        assert!(is_fixed("W", false) && !is_fixed("W", true) && !is_fixed("Shift+W", false));
        assert!(!is_fixed("F1", true) && !is_fixed("Alt+1", true));
        let kept = toml::from_str::<Toml>("chat-off = { W = \"1.1\", R = \"1.2\", F1 = 5 }").unwrap();
        assert_eq!(Hotkeys::read(&kept).off, [(Combo::read("R").unwrap(), Slot::new(1, 2))].into());
    }
}
