// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each button does, which bars are seen and how all of it is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use toml::{Table, Value as Toml};

use crate::hotkeys::Hotkeys;

/// Three at the bottom, three at the left and three at the right.
pub const BARS: u8 = 9;
pub const BUTTONS: u8 = 50;
/// The one that is never seen, with the actions that only have a key.
pub const OWN: u8 = 0;
/// Actions of one button, tried one after the other.
pub const PARTS: usize = 3;
/// The server takes no more than this from who talks.
const LONGEST: usize = 255;
/// The ones of the official client: two at the bottom and one at each side.
const FIRST_SHOWN: [u8; 4] = [1, 2, 4, 7];

/// Where the bars are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Bottom,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Self; 3] = [Self::Bottom, Self::Left, Self::Right];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn of(bar: u8) -> Self {
        match bar {
            0..=3 => Self::Bottom,
            4..=6 => Self::Left,
            _ => Self::Right,
        }
    }
}

/// One of the buttons, or one of the actions of a button that has many. Bars and buttons are counted from 1. The bar
/// `OWN` has the actions that no button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub bar: u8,
    pub button: u8,
    pub part: Option<u8>,
}

impl Slot {
    pub fn new(bar: u8, button: u8) -> Self {
        Self { bar, button, part: None }
    }

    /// Only of a whole button, written as `1.12`.
    pub fn read(text: &str) -> Option<Self> {
        let (bar, button) = text.split_once('.')?;
        let (bar, button) = (bar.parse().ok()?, button.parse().ok()?);
        ((OWN..=BARS).contains(&bar) && (1..=BUTTONS).contains(&button)).then(|| Self::new(bar, button))
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}.{}", self.bar, self.button)
    }
}

/// Where a spell is cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Toward {
    /// Where the character looks at, or wherever the spell goes by itself.
    #[default]
    Ahead,
    /// The player points to it after.
    Crosshair,
    /// Where the pointer is.
    Cursor,
    Target,
    Own,
}

/// How a thing is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Own,
    Target,
    Crosshair,
    Cursor,
    /// Puts it on, or takes it off.
    Equip,
    /// The same, also when it became another thing by being worn, as a ring whose time passes.
    Smart,
    Use,
}

const TOWARD: [(Toward, &str); 5] = [
    (Toward::Ahead, "ahead"),
    (Toward::Crosshair, "crosshair"),
    (Toward::Cursor, "cursor"),
    (Toward::Target, "target"),
    (Toward::Own, "self"),
];
const HOW: [(How, &str); 7] = [
    (How::Own, "self"),
    (How::Target, "target"),
    (How::Crosshair, "crosshair"),
    (How::Cursor, "cursor"),
    (How::Equip, "equip"),
    (How::Smart, "smart"),
    (How::Use, "use"),
];

fn name_of<T: PartialEq + Copy>(list: &[(T, &'static str)], one: T) -> &'static str {
    list.iter().find(|(known, _)| *known == one).map_or("", |(_, name)| name)
}

fn named<T: Copy>(list: &[(T, &'static str)], name: &str) -> Option<T> {
    list.iter().find(|(_, known)| *known == name).map(|(one, _)| *one)
}

impl Toward {
    pub fn name(self) -> &'static str {
        name_of(&TOWARD, self)
    }

    pub fn named(name: &str) -> Self {
        named(&TOWARD, name).unwrap_or_default()
    }
}

impl How {
    pub fn name(self) -> &'static str {
        name_of(&HOW, self)
    }

    pub fn named(name: &str) -> Option<Self> {
        named(&HOW, name)
    }

    pub fn is_worn(self) -> bool {
        matches!(self, Self::Equip | Self::Smart)
    }
}

/// What one press does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A spell is also something that is said, as in the files of the official client.
    Say {
        text: String,
        is_sent: bool,
        toward: Toward,
    },
    Use {
        id: u16,
        tier: u8,
        how: How,
    },
    /// Something that helps by itself. The button only shows when it can help again.
    Passive(u8),
}

impl Action {
    /// Something to say, without what the server would not take. `None` when nothing is left.
    pub fn say(text: &str, is_sent: bool, toward: Toward) -> Option<Self> {
        let text: String = text.chars().filter(|letter| !letter.is_control()).take(LONGEST).collect();
        let text = text.trim().to_owned();
        (!text.is_empty()).then_some(Self::Say { text, is_sent, toward })
    }

    fn read(value: &Toml) -> Option<Self> {
        if let Some(text) = value.get("say") {
            let is_sent = value.get("sent").and_then(Toml::as_bool).unwrap_or(true);
            let toward = value.get("toward").and_then(Toml::as_str).map(Toward::named).unwrap_or_default();
            return Self::say(text.as_str()?, is_sent, toward);
        }
        if let Some(id) = value.get("passive") {
            return Some(Self::Passive(u8::try_from(id.as_integer()?).ok()?));
        }
        let id = value.get("use")?.as_integer().and_then(|id| u16::try_from(id).ok()).filter(|&id| id > 0)?;
        let tier = value.get("tier").and_then(Toml::as_integer).and_then(|tier| u8::try_from(tier).ok()).unwrap_or(0);
        Some(Self::Use { id, tier, how: How::named(value.get("how")?.as_str()?)? })
    }

    fn kept(&self) -> Toml {
        let parts = match self {
            Self::Say { text, is_sent, toward } => {
                vec![("say", text.clone().into()), ("sent", (*is_sent).into()), ("toward", toward.name().into())]
            }
            Self::Passive(id) => vec![("passive", i64::from(*id).into())],
            Self::Use { id, tier, how } => {
                let tier = (*tier > 0).then(|| ("tier", i64::from(*tier).into()));
                [("use", i64::from(*id).into()), ("how", how.name().into())].into_iter().chain(tier).collect()
            }
        };
        table(parts)
    }
}

fn table(parts: Vec<(&str, Toml)>) -> Toml {
    Toml::Table(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Button {
    One(Action),
    /// Each one is only used while the ones before it wait.
    Many([Option<Action>; PARTS]),
}

pub type Buttons = BTreeMap<(u8, u8), Button>;

/// All that the player chose about the bars. The buttons and the keys are of a preset, and the rest of the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub shown: BTreeSet<u8>,
    /// Sides that are not seen, whatever is shown in them.
    pub hidden: BTreeSet<Side>,
    pub locked: BTreeSet<Side>,
    /// How many buttons at the beginning of each bar are out of sight.
    pub first: BTreeMap<u8, u8>,
    pub buttons: Buttons,
    pub keys: Hotkeys,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            shown: FIRST_SHOWN.into(),
            hidden: BTreeSet::new(),
            locked: BTreeSet::new(),
            first: BTreeMap::new(),
            buttons: BTreeMap::new(),
            keys: Hotkeys::default(),
        }
    }
}

impl Board {
    pub fn button(&self, slot: Slot) -> Option<&Button> {
        self.buttons.get(&(slot.bar, slot.button))
    }

    /// `None` for a button that has many, unless one of them is asked for.
    pub fn action(&self, slot: Slot) -> Option<&Action> {
        match (self.button(slot)?, slot.part) {
            (Button::One(action), None) => Some(action),
            (Button::Many(parts), Some(part)) => parts.get(usize::from(part))?.as_ref(),
            _ => None,
        }
    }

    pub fn put(&mut self, slot: Slot, action: Option<Action>) {
        let place = (slot.bar, slot.button);
        match (slot.part, action) {
            (Some(part), action) => {
                if let Some(Button::Many(parts)) = self.buttons.get_mut(&place)
                    && let Some(part) = parts.get_mut(usize::from(part))
                {
                    *part = action;
                }
            }
            (None, Some(action)) => drop(self.buttons.insert(place, Button::One(action))),
            (None, None) => drop(self.buttons.remove(&place)),
        }
    }

    /// Gives a button room for many actions. The one that it has comes first.
    pub fn divide(&mut self, slot: Slot) {
        let place = (slot.bar, slot.button);
        let first = match self.buttons.remove(&place) {
            Some(Button::One(action)) => [Some(action), None, None],
            Some(Button::Many(parts)) => parts,
            None => Default::default(),
        };
        self.buttons.insert(place, Button::Many(first));
    }

    /// Each one goes to the place of the other. A button with many never goes inside of another.
    pub fn swap(&mut self, one: Slot, other: Slot) {
        if one.part.is_none() && other.part.is_none() {
            let (first, second) = ((one.bar, one.button), (other.bar, other.button));
            let (from_first, from_second) = (self.buttons.remove(&first), self.buttons.remove(&second));
            self.buttons.extend(from_second.map(|button| (first, button)));
            self.buttons.extend(from_first.map(|button| (second, button)));
            return;
        }
        let is_many = |slot: Slot| slot.part.is_none() && matches!(self.button(slot), Some(Button::Many(_)));
        if !is_many(one) && !is_many(other) {
            let (from_one, from_other) = (self.action(one).cloned(), self.action(other).cloned());
            self.put(one, from_other);
            self.put(other, from_one);
        }
    }

    /// Takes away what every button of a bar does. The keys stay.
    pub fn clear(&mut self, bar: u8) {
        self.buttons.retain(|(own, _), _| *own != bar);
    }

    pub fn is_locked(&self, slot: Slot) -> bool {
        self.locked.contains(&Side::of(slot.bar))
    }

    /// Where another action that only has a key can go.
    pub fn free_own(&self) -> Option<Slot> {
        (1..=BUTTONS).map(|button| Slot::new(OWN, button)).find(|slot| self.button(*slot).is_none())
    }

    /// The bars of a side that are seen, from the left to the right or from the top to the bottom. At the left, the
    /// first one is beside the map.
    pub fn bars(&self, side: Side) -> Vec<u8> {
        if self.hidden.contains(&side) {
            return Vec::new();
        }
        let mut bars: Vec<_> = self.shown.iter().copied().filter(|&bar| Side::of(bar) == side).collect();
        if side == Side::Left {
            bars.reverse();
        }
        bars
    }

    /// Without the buttons and the keys. It comes from a file that anyone can change, so that what makes no sense is left
    /// out.
    pub fn read(kept: &Toml) -> Self {
        let numbers = |name: &str| kept.get(name).and_then(Toml::as_array).into_iter().flatten();
        let known = |bar: &u8| (1..=BARS).contains(bar);
        let shown = kept
            .get("shown")
            .map(|_| numbers("shown").filter_map(|bar| u8::try_from(bar.as_integer()?).ok()).filter(known).collect());
        let sides = |list: &str| {
            let is_in = |side: &Side| numbers(list).any(|name| name.as_str() == Some(side.name()));
            Side::ALL.into_iter().filter(is_in).collect()
        };
        let parts = |name: &str| kept.get(name).and_then(Toml::as_table).into_iter().flatten();
        let first = parts("first").filter_map(|(bar, first)| {
            let first = u8::try_from(first.as_integer()?).ok().filter(|first| *first < BUTTONS)?;
            Some((bar.parse().ok().filter(known)?, first))
        });
        Self {
            shown: shown.unwrap_or(FIRST_SHOWN.into()),
            hidden: sides("hidden"),
            locked: sides("locked"),
            first: first.collect(),
            buttons: Buttons::new(),
            keys: Hotkeys::default(),
        }
    }

    pub fn kept(&self) -> Toml {
        let names = |sides: &BTreeSet<Side>| Toml::Array(sides.iter().map(|side| side.name().into()).collect());
        let first = self.first.iter().map(|(bar, first)| (bar.to_string(), i64::from(*first).into()));
        table(vec![
            ("shown", Toml::Array(self.shown.iter().map(|&bar| i64::from(bar).into()).collect())),
            ("hidden", names(&self.hidden)),
            ("locked", names(&self.locked)),
            ("first", Toml::Table(first.collect())),
        ])
    }
}

/// As `Board::read`.
pub fn read_buttons(kept: &Toml) -> Buttons {
    let buttons = kept.as_table().into_iter().flatten().filter_map(|(slot, value)| {
        let button = match value.get("many").and_then(Toml::as_array) {
            Some(many) => {
                let mut parts: [Option<Action>; PARTS] = Default::default();
                parts.iter_mut().zip(many).for_each(|(part, value)| *part = Action::read(value));
                Button::Many(parts)
            }
            None => Button::One(Action::read(value)?),
        };
        Slot::read(slot).map(|slot| ((slot.bar, slot.button), button))
    });
    buttons.collect()
}

pub fn kept_buttons(buttons: &Buttons) -> Toml {
    let buttons = buttons.iter().map(|(&(bar, button), what)| {
        let what = match what {
            Button::One(action) => action.kept(),
            Button::Many(parts) => {
                // An empty one keeps the place of the others.
                let parts = parts.iter().map(|part| part.as_ref().map_or(Toml::Table(Table::new()), Action::kept));
                table(vec![("many", Toml::Array(parts.collect()))])
            }
        };
        (Slot::new(bar, button).to_string(), what)
    });
    Toml::Table(buttons.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> Action {
        Action::say(text, true, Toward::Ahead).unwrap()
    }

    #[test]
    fn what_was_chosen_is_kept_and_read_again() {
        let mut board = Board::default();
        board.put(Slot::new(1, 1), Some(Action::Use { id: 266, tier: 0, how: How::Own }));
        board.put(Slot::new(9, 50), Some(Action::Use { id: 3043, tier: 4, how: How::Equip }));
        board.put(Slot::new(2, 3), Some(Action::Say { text: "hi".into(), is_sent: false, toward: Toward::Cursor }));
        board.divide(Slot::new(2, 3));
        board.put(Slot { bar: 2, button: 3, part: Some(2) }, Some(say("exori")));
        board.locked.insert(Side::Left);
        board.hidden.insert(Side::Right);
        board.first.insert(1, 7);
        board.shown.remove(&7);
        let read = |kept: Toml| toml::from_str::<Toml>(&toml::to_string(&kept).unwrap()).unwrap();
        assert_eq!(read_buttons(&read(kept_buttons(&board.buttons))), board.buttons);
        let look = Board { buttons: Buttons::new(), ..board };
        assert_eq!(Board::read(&read(look.kept())), look);
        assert_eq!(Board::read(&Board::default().kept()), Board::default());
    }

    #[test]
    fn a_file_with_nonsense_only_loses_the_nonsense() {
        let text = r#"
            shown = [0, 3, 40, -1, "a"]
            locked = ["right", "center", 5]
            first = { "1" = 200, "x" = 1, "3" = 4 }
            [buttons]
            "1.1" = { use = 70000, how = "self" }
            "1.2" = { use = 266, how = "throw" }
            "1.3" = { say = "  \n " }
            "1.4" = { say = "exura", toward = "moon" }
            "12.1" = { say = "exura" }
            "1.51" = { say = "exura" }
            "2.1" = { many = [{}, { say = "exori" }, 5, 6, 7] }
        "#;
        let kept = toml::from_str::<Toml>(text).unwrap();
        let board = Board { buttons: read_buttons(&kept["buttons"]), ..Board::read(&kept) };
        assert_eq!((board.shown, board.locked), ([3].into(), [Side::Right].into()));
        assert_eq!(board.first, [(3, 4)].into());
        let many = Button::Many([None, Some(say("exori")), None]);
        assert_eq!(board.buttons, [((1, 4), Button::One(say("exura"))), ((2, 1), many)].into());
        assert_eq!(Board::read(&Toml::Integer(3)), Board::default());
    }

    #[test]
    fn a_bar_is_cleared_alone_and_a_hidden_side_keeps_its_bars() {
        let mut board = Board::default();
        for bar in [1, 2] {
            board.put(Slot::new(bar, 1), Some(say("exura")));
        }
        board.clear(1);
        assert!(board.button(Slot::new(1, 1)).is_none() && board.button(Slot::new(2, 1)).is_some());
        board.hidden.insert(Side::Bottom);
        assert_eq!((board.bars(Side::Bottom), board.bars(Side::Left)), (vec![], vec![4]));
        board.hidden.clear();
        assert_eq!(board.bars(Side::Bottom), [1, 2]);
    }

    #[test]
    fn two_actions_change_places() {
        let (first, second) = (Slot::new(1, 1), Slot::new(4, 2));
        let part = |part| Slot { part: Some(part), ..first };
        let mut board = Board::default();
        board.put(first, Some(say("one")));
        board.swap(first, second);
        assert!(board.button(first).is_none() && board.action(second) == Some(&say("one")));
        board.divide(first);
        board.swap(second, part(1));
        assert!(board.button(second).is_none() && board.action(part(1)) == Some(&say("one")));
        // It cannot be inside of itself, nor inside of another one.
        let before = board.clone();
        board.swap(first, part(0));
        assert_eq!(board, before);
        board.swap(part(1), part(2));
        assert_eq!((board.action(part(1)), board.action(part(2))), (None, Some(&say("one"))));
    }
}
