// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The menu of a button.

use kinetix_script::entry_of;
use kinetix_ui::Value;

use super::board::{Action, Button, Slot};
use super::windows::Kind;
use super::{ActionBars, Reach};
use crate::hotkeys::Does;
use crate::layouts::Layouts;
use crate::stage::{Asker, Stage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Edit(Kind),
    /// Gives the button room for many actions, or shows the ones it has.
    OpenMany,
    CloseMany,
    Clear,
}

impl ActionBars {
    pub(super) fn open_menu(&mut self, slot: Slot, stage: &mut Stage) {
        let button = self.board.button(slot);
        let is_many = slot.part.is_none() && matches!(button, Some(Button::Many(_)));
        let action = self.board.action(slot);
        let is_spell = |action: &Action| matches!(action, Action::Say { text, .. } if self.spells.find(text).is_some());
        let has = |kind| {
            action.is_some_and(|action| match kind {
                Kind::Spell => is_spell(action),
                Kind::Object => matches!(action, Action::Use { .. }),
                Kind::Text => matches!(action, Action::Say { .. }) && !is_spell(action),
                Kind::Passive => matches!(action, Action::Passive(_)),
                Kind::Hotkey => false,
            })
        };
        let mut acts = Vec::new();
        // ASSUMED(15.40): a button with many actions only has the entries that are of all of it.
        if !is_many {
            acts.extend([Kind::Spell, Kind::Object, Kind::Text, Kind::Passive].map(|kind| {
                let verb = if has(kind) { "edit" } else { "assign" };
                (Act::Edit(kind), verb, kind.name())
            }));
        }
        if slot.part.is_none() {
            acts.push(match is_many {
                _ if self.opened == Some(slot) => (Act::CloseMany, "close", "many"),
                true => (Act::OpenMany, "edit", "many"),
                false => (Act::OpenMany, "assign", "many"),
            });
            let has_key = self.board.keys.of(Does::Press(slot), self.is_chat_on).iter().any(Option::is_some);
            acts.push((Act::Edit(Kind::Hotkey), if has_key { "edit" } else { "assign" }, "hotkey"));
        }
        let tr =
            |key: &str, values: &[(&str, Value)]| stage.interface.translate(&format!("actions.menu.{key}"), values);
        let mut entries: Vec<_> = (0..)
            .zip(&acts)
            .map(|(number, (_, verb, what)): (u32, _)| {
                let text = tr(verb, &[("what", tr(what, &[]).into())]);
                entry_of(&number.to_string(), &text, "", None, false)
            })
            .collect();
        if action.is_some() || is_many {
            entries.push(Value::map([("separator", true.into())]));
            entries.push(entry_of(&acts.len().to_string(), &tr("clear", &[]), "", None, false));
            acts.push((Act::Clear, "", ""));
        }
        self.acts = acts.into_iter().map(|(act, ..)| act).collect();
        self.menu_of = Some(slot);
        stage.open_things_menu(Asker::ActionBars, entries);
    }

    /// Does what was chosen.
    pub(super) fn follow_menu(&mut self, reach: &Reach<'_>, stage: &mut Stage, layouts: &Layouts) {
        let act = stage.take_choice(Asker::ActionBars).and_then(|chosen| self.acts.get(chosen).copied());
        let (Some(act), Some(slot)) = (act, self.menu_of) else { return };
        match act {
            Act::Edit(kind) => self.start_draft(kind, slot, reach, stage),
            Act::OpenMany => {
                if !matches!(self.board.button(slot), Some(Button::Many(_))) {
                    self.board.divide(slot);
                    self.keep(layouts);
                }
                self.opened = Some(slot);
            }
            Act::CloseMany => self.opened = None,
            Act::Clear => {
                self.board.put(slot, None);
                self.opened = self.opened.filter(|opened| *opened != slot);
                self.keep(layouts);
            }
        }
        self.is_stale = true;
    }
}
