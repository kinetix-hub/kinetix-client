// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which keys do what: the buttons of the bars, the actions of the player and the ones of the client. Each has two at
//! most, and others while the chat is off, when the letters are free.

mod combo;
mod deeds;

use std::collections::BTreeMap;

use toml::Value as Toml;

pub use combo::Combo;
pub use deeds::Deed;

use crate::action_bars::Slot;

/// Keys that one thing can have.
pub const KEYS: usize = 2;
/// The buttons that F1 to F12 press at first.
const FIRST_BUTTONS: std::ops::RangeInclusive<u8> = 1..=12;

/// What a key leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Does {
    Press(Slot),
    Deed(Deed),
}

impl Does {
    /// As it is written in the files.
    pub fn name(self) -> String {
        match self {
            Self::Press(slot) => slot.to_string(),
            Self::Deed(deed) => deed.name().to_owned(),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Deed::named(name).map(Self::Deed).or_else(|| Slot::read(name).map(Self::Press))
    }

    /// Whether it can have this key.
    pub fn takes(self, combo: Combo, is_chat_on: bool) -> bool {
        !combo.is_fixed(is_chat_on) && (combo.is_single() || !matches!(self, Self::Deed(deed) if deed.needs_single()))
    }
}

type Keys = [Option<Combo>; KEYS];

/// The keys of one way of the chat. No key is there twice.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Way(BTreeMap<Does, Keys>);

impl Way {
    /// As in the official client.
    fn first(is_chat_on: bool) -> Self {
        let deeds = Deed::with_keys(is_chat_on).map(|(deed, keys)| (Does::Deed(deed), keys));
        let buttons = FIRST_BUTTONS.map(|button| {
            (Does::Press(Slot::new(1, button)), Combo::read(&format!("F{button}")).into_iter().collect())
        });
        let mut way = Self(BTreeMap::new());
        for (does, keys) in deeds.chain(buttons) {
            keys.into_iter().zip(0..).for_each(|(combo, place)| way.give(does, place, Some(combo)));
        }
        way
    }

    /// The key is taken from who had it.
    fn give(&mut self, does: Does, place: usize, combo: Option<Combo>) {
        if combo.is_some() {
            self.0.values_mut().flatten().filter(|own| **own == combo).for_each(|own| *own = None);
        }
        if let Some(own) = self.0.entry(does).or_default().get_mut(place) {
            *own = combo;
        }
        self.0.retain(|_, keys| keys.iter().any(Option::is_some));
    }

    fn of(&self, does: Does) -> Keys {
        self.0.get(&does).copied().unwrap_or_default()
    }

    /// Over the first ones, so that what the player never changed follows the client.
    fn read(kept: Option<&Toml>, is_chat_on: bool) -> Self {
        let mut way = Self::first(is_chat_on);
        let Some(kept) = kept.and_then(Toml::as_table) else { return way };
        // Before there were two keys for each, the key was the name and only the buttons were there, all of them.
        if kept.values().any(Toml::is_str) {
            way.0.retain(|does, _| matches!(does, Does::Deed(_)));
            for (key, slot) in kept {
                if let (Some(combo), Some(slot)) = (Combo::read(key), slot.as_str().and_then(Slot::read))
                    && Does::Press(slot).takes(combo, is_chat_on)
                {
                    way.give(Does::Press(slot), 0, Some(combo));
                }
            }
            return way;
        }
        let known = kept.iter().filter_map(|(name, keys)| Some((Does::named(name)?, keys.as_array()?)));
        let known: Vec<_> = known.collect();
        for (does, _) in &known {
            way.0.remove(does);
        }
        for (does, keys) in known {
            for (place, key) in keys.iter().take(KEYS).enumerate() {
                let combo = key.as_str().and_then(Combo::read).filter(|combo| does.takes(*combo, is_chat_on));
                if combo.is_some() {
                    way.give(does, place, combo);
                }
            }
        }
        way
    }

    /// Only what is not as at first.
    fn kept(&self, is_chat_on: bool) -> Toml {
        let first = Self::first(is_chat_on);
        let all = self.0.keys().chain(first.0.keys()).filter(|does| self.of(**does) != first.of(**does));
        let keys = |keys: Keys| match keys {
            [None, None] => Vec::new(),
            // An empty one keeps the place of the other.
            [one, None] => vec![text(one)],
            both => both.map(text).to_vec(),
        };
        Toml::Table(all.map(|does| (does.name(), Toml::Array(keys(self.of(*does))))).collect())
    }
}

fn text(combo: Option<Combo>) -> Toml {
    combo.map(|combo| combo.to_string()).unwrap_or_default().into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkeys {
    on: Way,
    off: Way,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self { on: Way::first(true), off: Way::first(false) }
    }
}

impl Hotkeys {
    fn way(&self, is_chat_on: bool) -> &Way {
        if is_chat_on { &self.on } else { &self.off }
    }

    /// What a key leads to.
    pub fn does(&self, combo: Combo, is_chat_on: bool) -> Option<Does> {
        let all = &self.way(is_chat_on).0;
        all.iter().find(|(_, keys)| keys.contains(&Some(combo))).map(|(does, _)| *does)
    }

    /// The keys of something, each one in its place.
    pub fn of(&self, does: Does, is_chat_on: bool) -> Keys {
        self.way(is_chat_on).of(does)
    }

    /// Everything that has a key.
    pub fn all(&self, is_chat_on: bool) -> impl Iterator<Item = Does> {
        self.way(is_chat_on).0.keys().copied()
    }

    pub fn give(&mut self, does: Does, place: usize, combo: Option<Combo>, is_chat_on: bool) {
        let way = if is_chat_on { &mut self.on } else { &mut self.off };
        way.give(does, place, combo);
    }

    /// Gives some of what there is the keys that it had at first, and to the rest only takes these.
    pub fn reset(&mut self, is_reset: impl Fn(Does) -> bool) {
        for (way, is_chat_on) in [(&mut self.on, true), (&mut self.off, false)] {
            way.0.retain(|does, _| !is_reset(*does));
            for (does, keys) in Way::first(is_chat_on).0.into_iter().filter(|(does, _)| is_reset(*does)) {
                let keys = keys.into_iter().enumerate().filter(|(_, combo)| combo.is_some());
                keys.for_each(|(place, combo)| way.give(does, place, combo));
            }
        }
    }

    /// It comes from a file that anyone can change, so that what makes no sense is left out.
    pub fn read(kept: &Toml) -> Self {
        Self { on: Way::read(kept.get("chat-on"), true), off: Way::read(kept.get("chat-off"), false) }
    }

    pub fn kept(&self) -> Toml {
        let ways = [("chat-on".into(), self.on.kept(true)), ("chat-off".into(), self.off.kept(false))];
        Toml::Table(ways.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(text: &str) -> Combo {
        Combo::read(text).unwrap()
    }

    fn deed(name: &str) -> Does {
        Does::Deed(Deed::named(name).unwrap())
    }

    const FIRST: Does = Does::Press(Slot { bar: 1, button: 1, part: None });

    #[test]
    fn the_first_keys_are_all_there_and_none_twice() {
        for is_chat_on in [true, false] {
            let way = Way::first(is_chat_on);
            for (deed, keys) in Deed::with_keys(is_chat_on) {
                let own: Vec<_> = way.of(Does::Deed(deed)).into_iter().flatten().collect();
                assert_eq!(own, keys, "{}", deed.name());
                assert!(keys.iter().all(|key| Does::Deed(deed).takes(*key, is_chat_on)), "{}", deed.name());
                assert_eq!(Does::named(deed.name()), Some(Does::Deed(deed)));
            }
        }
        let keys = Hotkeys::default();
        assert_eq!(keys.does(combo("F12"), true), Some(Does::Press(Slot::new(1, 12))));
        assert_eq!(
            (keys.does(combo("Space"), false), keys.does(combo("Space"), true)),
            (Some(deed("attack-next")), None)
        );
        assert_eq!(keys.does(combo("Return"), true), Some(deed("send-line")));
        assert_eq!(keys.does(combo("Return"), false), Some(deed("chat-once")));
    }

    #[test]
    fn a_key_leads_to_one_thing_in_each_way_of_the_chat() {
        let mut keys = Hotkeys::default();
        keys.give(deed("stop"), 1, Some(combo("F1")), true);
        assert_eq!(keys.of(deed("stop"), true), [Some(combo("Esc")), Some(combo("F1"))]);
        assert_eq!(keys.of(FIRST, true), [None, None]);
        assert_eq!(keys.does(combo("F1"), false), Some(FIRST));
        keys.give(deed("stop"), 0, None, true);
        assert_eq!((keys.does(combo("Esc"), true), keys.does(combo("F1"), true)), (None, Some(deed("stop"))));
        assert_eq!(Hotkeys::read(&keys.kept()), keys);
        assert_eq!(Hotkeys::read(&Hotkeys::default().kept()), Hotkeys::default());
        keys.reset(|does| matches!(does, Does::Deed(_)));
        assert_eq!((keys.does(combo("Esc"), true), keys.of(FIRST, true)), (Some(deed("stop")), [None, None]));
        keys.reset(|_| true);
        assert_eq!(keys, Hotkeys::default());
        assert_eq!(Hotkeys::default().kept(), toml::from_str::<Toml>("chat-on = {}\nchat-off = {}").unwrap());
    }

    #[test]
    fn a_file_with_nonsense_only_loses_the_nonsense() {
        let text = r#"
            chat-off = { "1.1" = ["Up", "R"], dance = ["Y"], go-north = ["Ctrl+W", "I"], stop = 5, "2.1" = ["Space", 3] }
        "#;
        let keys = Hotkeys::read(&toml::from_str::<Toml>(text).unwrap());
        assert_eq!(keys.of(FIRST, false), [None, Some(combo("R"))]);
        assert_eq!(keys.of(deed("go-north"), false), [None, Some(combo("I"))], "walking needs a single key");
        assert_eq!(keys.of(deed("stop"), false), [Some(combo("Esc")), None]);
        assert_eq!(keys.does(combo("Space"), false), Some(Does::Press(Slot::new(2, 1))), "what was chosen comes first");
        assert_eq!(Hotkeys::read(&Toml::Integer(1)), Hotkeys::default());
    }

    #[test]
    fn the_files_from_before_are_still_read() {
        let kept = toml::from_str::<Toml>("chat-on = { F1 = \"2.5\", Up = \"1.1\", \"=\" = \"1.2\" }").unwrap();
        let keys = Hotkeys::read(&kept);
        assert_eq!(keys.does(combo("F1"), true), Some(Does::Press(Slot::new(2, 5))));
        assert_eq!(keys.does(combo("="), true), Some(Does::Press(Slot::new(1, 2))));
        assert_eq!(keys.does(combo("F2"), true), None, "it was taken away before");
        assert_eq!(keys.does(combo("Esc"), true), Some(deed("stop")));
    }
}
