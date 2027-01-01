// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The menu that opens with the right button. The one of a text field is of the client; the others are of scripts.

use kinetix_script::entry_of;
use kinetix_ui::{Event, Value};

use super::Stage;
use crate::typing::{EDITS, edit};

const WINDOW: &str = "context-menu";

/// Who asked for the menu that is open.
#[derive(Default)]
pub enum Menu {
    #[default]
    Field,
    Script(usize),
    /// Something of the game. Each entry is known by its place.
    Thing(Asker),
}

/// Who waits for what is chosen in the menu of something of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    Hands,
    ActionBars,
    Minimap,
    Loot,
    Imbuing,
}

impl Stage {
    pub(super) fn open_menu(&mut self, menu: Menu, entries: Vec<Value>) {
        self.interface.close(WINDOW);
        self.change("menu.entries", Value::List(entries));
        self.menu = menu;
        self.open_window(WINDOW);
    }

    /// Opens the menu of a thing of the game, unless there is nothing to do with it.
    pub fn open_things_menu(&mut self, asker: Asker, entries: Vec<Value>) {
        if !entries.is_empty() {
            self.open_menu(Menu::Thing(asker), entries);
        }
    }

    /// The place of the entry that was chosen in the menu that this one asked for.
    pub fn take_choice(&mut self, asker: Asker) -> Option<usize> {
        self.chosen.take_if(|(own, _)| *own == asker).map(|(_, choice)| choice)
    }

    /// Opens the menu of a field, or does what was chosen. Returns whether the event was for this.
    pub(super) fn answer_menu(&mut self, event: &Event) -> bool {
        if event.name == "right-click" && self.interface.is_in_field(event) {
            let has_chosen = self.interface.selected().is_some();
            let entry = |(name, letter): (&str, _)| {
                let text = self.interface.translate(&format!("context-menu.{name}"), &[]);
                let shortcut = format!("Ctrl+{}", format!("{letter:?}").trim_start_matches("Key"));
                entry_of(name, &text, &shortcut, None, matches!(name, "cut" | "copy") && !has_chosen)
            };
            let entries = EDITS.map(entry).to_vec();
            self.open_menu(Menu::Field, entries);
            return true;
        }
        if event.name != "click" || &*event.window != WINDOW {
            return false;
        }
        let Ok(Some(entry)) = self.interface.find(event, ".face") else { return true };
        let id = match self.interface.details(entry).0 {
            Value::Map(entry) => entry.get("id").map(ToString::to_string).unwrap_or_default(),
            _ => return true,
        };
        self.interface.close(WINDOW);
        match self.menu {
            Menu::Field => {
                edit(&id, &mut self.interface);
            }
            Menu::Thing(asker) => self.chosen = id.parse().ok().map(|choice| (asker, choice)),
            Menu::Script(number) => {
                let mut answered = vec![Vec::new(); self.scripts.len()];
                if let (Some(running), Some(mistakes)) = (self.scripts.get_mut(number), answered.get_mut(number)) {
                    mistakes.extend(running.script.choose(&id).err());
                }
                self.finish(answered);
            }
        }
        true
    }
}
