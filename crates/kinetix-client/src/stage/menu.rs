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
}

impl Stage {
    pub(super) fn open_menu(&mut self, menu: Menu, entries: Vec<Value>) {
        self.interface.close(WINDOW);
        self.change("menu.entries", Value::List(entries));
        self.menu = menu;
        self.open_window(WINDOW);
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
            Menu::Script(number) => {
                let Some(script) = self.scripts.get_mut(number) else { return true };
                let error = script.choose(&id).err();
                let commands = script.take_commands();
                commands.into_iter().for_each(|command| self.obey(number, command));
                if let Some(error) = error {
                    self.report(vec![error.to_string()]);
                }
            }
        }
        true
    }
}
