// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How each button is seen.

use std::collections::BTreeSet;
use std::time::Instant;

use kinetix_assets::{Appearances, Spell, SpellGroup, Spells};
use kinetix_protocol::{Item, SpellPart};
use kinetix_state::State;
use kinetix_ui::{Interface, Value};

use super::board::{Action, Board, Button, How, PARTS, Side, Slot, Toward};
use super::waits::{Wait, Waits};
use crate::hotkeys::{Combo, Does};
use crate::options::Buttons;

/// Places of the body that something can be in.
const WORN: std::ops::RangeInclusive<u8> = 1..=10;
const ORDER: [&str; PARTS] = ["I", "II", "III"];

pub struct Scene<'a> {
    pub state: &'a State,
    pub files: &'a Appearances,
    pub spells: &'a Spells,
    pub board: &'a Board,
    pub news: &'a BTreeSet<Slot>,
    pub waits: &'a Waits,
    pub is_chat_on: bool,
    pub wanted: Buttons,
    pub now: Instant,
    pub interface: &'a Interface,
}

impl Scene<'_> {
    fn tr(&self, key: &str, values: &[(&str, Value)]) -> String {
        self.interface.translate(&format!("actions.{key}"), values)
    }

    /// The spell of an action, with what is said to it.
    pub fn spell<'a>(&'a self, action: &'a Action) -> Option<(&'a Spell, &'a str)> {
        match action {
            Action::Say { text, .. } => self.spells.find(text),
            Action::Use { .. } | Action::Passive(_) => None,
        }
    }

    /// How long until the action can be done again.
    pub fn wait(&self, action: &Action) -> Option<Wait> {
        let wait = match action {
            Action::Say { .. } => self.waits.of_spell(self.spell(action)?.0),
            Action::Passive(id) => self.waits.passive(*id, self.now).1,
            Action::Use { how: How::Equip | How::Smart, .. } => None,
            Action::Use { id, .. } => {
                let rune = self.spells.of_rune(*id);
                let is_shared = rune.is_some() || is_used_with(self.files, *id);
                self.waits.of_thing(rune).filter(|_| is_shared)
            }
        };
        wait.filter(|wait| wait.until > self.now)
    }

    /// What a press does now: of many, the first one that does not wait. When all of them do, it is only shown.
    pub fn current(&self, slot: Slot) -> Option<&Action> {
        match self.board.button(slot)? {
            Button::Many(parts) if slot.part.is_none() => {
                let free = parts.iter().flatten().find(|action| self.wait(action).is_none());
                free.or_else(|| parts.iter().flatten().next())
            }
            _ => self.board.action(slot),
        }
    }

    fn is_worn(&self, action: &Action) -> bool {
        let Action::Use { id, tier, how } = action else { return false };
        how.is_worn() && worn_as(*id, *tier, *how, self.state, self.files).is_some()
    }

    /// Whether the character has what it needs.
    fn is_possible(&self, action: &Action) -> bool {
        match action {
            Action::Use { id, tier, how } => {
                self.state.carried(*id, how.is_worn().then_some(*tier)) > 0 || self.is_worn(action)
            }
            Action::Passive(id) => self.waits.passive(*id, self.now).0,
            Action::Say { .. } => self.spell(action).is_none_or(|(spell, _)| can_cast(spell, self.state)),
        }
    }

    /// What an action does, in a few words.
    pub fn describe(&self, action: &Action) -> String {
        match action {
            Action::Use { id: _, tier, how } => {
                let name = self.tr("hint.object", &[]);
                let name = match tier {
                    0 => name,
                    _ => self.tr("hint.tier", &[("name", name.into()), ("tier", u32::from(*tier).into())]),
                };
                self.tr(&format!("hint.use.{}", how.name()), &[("name", name.into())])
            }
            Action::Passive(id) => self.passive(*id),
            Action::Say { text, .. } => match self.spell(action) {
                Some((spell, _)) => self.tr("hint.cast", &[("name", spell.name.as_str().into())]),
                None => self.tr("hint.say", &[("text", text.as_str().into())]),
            },
        }
    }

    pub fn passive(&self, id: u8) -> String {
        PASSIVES.iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, name)| self.tr(name, &[]))
    }

    /// The keys that press a button now.
    fn keys(&self, slot: Slot) -> impl Iterator<Item = Combo> {
        self.board.keys.of(Does::Press(slot), self.is_chat_on).into_iter().flatten()
    }

    fn hint(&self, slot: Slot, action: Option<&Action>) -> String {
        let mut lines = Vec::new();
        let mut add = |label: &str, value: String| {
            lines.push(self.tr("hint.line", &[("label", self.tr(label, &[]).into()), ("value", value.into())]));
        };
        match action {
            Some(action @ Action::Use { id, .. }) => {
                add("hint.action", self.describe(action));
                add("hint.amount", self.state.carried(*id, None).to_string());
            }
            Some(action @ Action::Say { text, is_sent, .. }) => {
                add("hint.action", self.describe(action));
                if self.spell(action).is_some() {
                    add("hint.formula", text.clone());
                }
                add("hint.sent", self.tr(if *is_sent { "hint.yes" } else { "hint.no" }, &[]));
            }
            Some(action @ Action::Passive(_)) => add("hint.passive", self.describe(action)),
            None => {}
        }
        let keys: Vec<_> = self.keys(slot).map(|combo| combo.to_string()).collect();
        if !keys.is_empty() && slot.part.is_none() {
            add("hint.keys", keys.join(", "));
        }
        lines.join("\n")
    }

    /// The button, without how long it waits, which changes all the time.
    pub fn face(&self, slot: Slot, is_open: bool) -> Value {
        let action = self.current(slot);
        let button = self.board.button(slot);
        let is_many = slot.part.is_none() && matches!(button, Some(Button::Many(_)));
        let is_worn = action.is_some_and(|action| self.is_worn(action));
        let look = match action {
            None => "empty",
            Some(_) if is_worn => "worn",
            Some(_) => "full",
        };
        let key = self.keys(slot).next().filter(|_| self.wanted.key && slot.part.is_none());
        let mut face = Value::map([
            ("look", look.into()),
            ("many", is_many.into()),
            ("dim", action.is_some_and(|action| !self.is_possible(action)).into()),
            ("key", key.map_or(Value::Nil, |key| key.short().into())),
            ("hint", if self.wanted.hint { self.hint(slot, action).into() } else { Value::Nil }),
        ]);
        let Value::Map(parts) = &mut face else { return face };
        let mut add = |name: &str, value: Value| drop(parts.insert(name.to_owned(), value));
        match action {
            Some(Action::Use { id, how, .. }) => {
                add("thing", Value::map([("id", u32::from(*id).into()), ("amount", 1_u32.into())]));
                if !how.is_worn() && self.wanted.amount {
                    add("count", short_amount(self.state.carried(*id, None)).into());
                }
            }
            Some(action @ Action::Say { text, .. }) => match self.spell(action) {
                Some((spell, rest)) if spell.icon.is_some() => {
                    if self.state.conditions().virtue == Some(spell.id) {
                        add("active", true.into());
                    }
                    add("icon", spell.icon.map_or(Value::Nil, |icon| u32::from(icon).into()));
                    if self.wanted.parameter {
                        add("parameter", rest.into());
                    }
                }
                _ => add("text", text.as_str().into()),
            },
            Some(Action::Passive(id)) => add("passive", place_of_passive(*id)),
            None => {}
        }
        if self.news.contains(&slot) {
            add("news", true.into());
        }
        if is_many && is_open {
            add("popup", Value::List(vec![self.popup(slot)]));
        }
        face
    }

    /// The three actions of a button, in the order that they are seen: the first one is beside the button.
    fn popup(&self, slot: Slot) -> Value {
        let side = Side::of(slot.bar);
        let parts = parts(side).map(|part| self.face(Slot { part: Some(part), ..slot }, false));
        let order = self::parts(side).map(|part| Value::from(*ORDER.get(usize::from(part)).unwrap_or(&"")));
        Value::map([("parts", Value::List(parts.collect())), ("order", Value::List(order.collect()))])
    }
}

/// What a character can have, by the number that the server gives it, and its name in the languages.
pub const PASSIVES: [(u8, &str); 1] = [(1, "gift-of-life")];

/// Its place in the images.
pub fn place_of_passive(id: u8) -> Value {
    id.checked_sub(1).map_or(Value::Nil, |place| u32::from(place).into())
}

/// Whether the character can cast a spell now.
// ASSUMED(15.40): the help says "a spell which your character cannot use". Here it was not learned, or the level or the
// mana are not enough.
pub fn can_cast(spell: &Spell, state: &State) -> bool {
    let player = state.player();
    let mana = i64::from(spell.mana) + state.change_of(spell.id, SpellPart::Mana);
    state.knows(spell.id) && u32::from(player.level) >= spell.level && i64::from(player.mana) >= mana
}

/// What the character wears of an action that puts something on.
pub fn worn_as<'a>(id: u16, tier: u8, how: How, state: &'a State, files: &Appearances) -> Option<&'a Item> {
    let became = |worn: &Item| how == How::Smart && files.object(worn.id).is_some_and(|worn| worn.unworn == id);
    let worn = WORN.into_iter().filter_map(|slot| state.worn(slot));
    worn.into_iter().find(|item| (item.id == id && item.tier == tier) || became(item))
}

/// Which of the actions of a button is seen first. Over a button and at its left, the last one.
pub fn parts(side: Side) -> impl Iterator<Item = u8> {
    let last = PARTS as u8 - 1;
    (0..=last).map(move |place| if side == Side::Left { place } else { last - place })
}

pub fn is_used_with(files: &Appearances, id: u16) -> bool {
    files.object(id).is_some_and(|object| object.flags.has(kinetix_assets::Flags::USED_WITH))
}

/// Up to four letters, which is what fits.
fn short_amount(amount: u32) -> String {
    match amount {
        0..1000 => amount.to_string(),
        1000..1_000_000 => format!("{}k", amount / 1000),
        _ => "999k".into(),
    }
}

/// Where a spell can be cast, from the one that comes first.
pub fn towards(spell: &Spell) -> &'static [Toward] {
    match spell {
        Spell { is_aimed: true, .. } => &[Toward::Crosshair, Toward::Cursor, Toward::Target, Toward::Own],
        Spell { can_turn: true, .. } => &[Toward::Ahead, Toward::Cursor, Toward::Target],
        _ => &[],
    }
}

/// One of the icons of the bar with the waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    is_group: bool,
    icon: u32,
    hint: String,
    /// `None` when it does not wait.
    pub percent: Option<u32>,
}

impl Waiting {
    pub fn value(&self) -> Value {
        Value::map([
            ("icon", self.icon.into()),
            ("hint", self.hint.as_str().into()),
            ("percent", self.percent.map_or(Value::Nil, Value::from)),
        ])
    }

    pub fn is_same(&self, other: &Self) -> bool {
        (self.is_group, self.icon, &self.hint) == (other.is_group, other.icon, &other.hint)
    }
}

/// What each one is called in the languages.
pub const GROUPS: [(SpellGroup, &str); 11] = [
    (SpellGroup::Attack, "attack"),
    (SpellGroup::Healing, "healing"),
    (SpellGroup::Support, "support"),
    (SpellGroup::Special, "special"),
    (SpellGroup::Conjure, "conjure"),
    (SpellGroup::Crippling, "crippling"),
    (SpellGroup::Focus, "focus"),
    (SpellGroup::UltimateStrikes, "ultimate-strikes"),
    (SpellGroup::GreatBeams, "great-beams"),
    (SpellGroup::BurstsOfNature, "bursts-of-nature"),
    (SpellGroup::Stance, "stance"),
];

impl Scene<'_> {
    /// The kinds of spells and the spells that wait.
    // ASSUMED(15.40): the three common kinds are always there, and the others only while they wait. The official client
    // decides it out of the QML.
    pub fn waiting(&self) -> [Vec<Waiting>; 2] {
        let percent = |wait: Option<Wait>| wait.filter(|wait| wait.until > self.now).map(|wait| wait.percent(self.now));
        let groups = GROUPS.iter().filter_map(|(group, name)| {
            let percent = percent(self.waits.group(*group));
            let is_common = *group as u8 <= SpellGroup::Support as u8;
            let hint = self.tr(&format!("groups.{name}"), &[]);
            let icon = u32::from(*group as u8) - 1;
            (is_common || percent.is_some()).then_some(Waiting { is_group: true, icon, hint, percent })
        });
        let spells = self.waits.spells().filter_map(|(id, wait)| {
            let (spell, percent) = (self.spells.get(id)?, percent(Some(wait))?);
            let seconds = wait.whole.as_millis().div_ceil(1000) as u32;
            let hint = self.tr("wait", &[("name", spell.name.as_str().into()), ("seconds", seconds.into())]);
            Some(Waiting { is_group: false, icon: spell.icon?.into(), hint, percent: Some(percent) })
        });
        [groups.collect(), spells.collect()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_never_has_more_than_four_letters() {
        assert_eq!(
            [0, 999, 1000, 45_999, 999_999, u32::MAX].map(short_amount),
            ["0", "999", "1k", "45k", "999k", "999k"]
        );
    }

    #[test]
    fn the_first_action_is_beside_the_button() {
        assert_eq!(parts(Side::Bottom).collect::<Vec<_>>(), [2, 1, 0]);
        assert_eq!(parts(Side::Left).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(parts(Side::Right).collect::<Vec<_>>(), [2, 1, 0]);
    }
}
