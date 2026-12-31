// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which preset a character uses, and what the keys change in the bars.

use kinetix_ui::Value;
use toml::Value as Toml;

use super::board::{BARS, Board, Side};
use super::presets::{Preset, Presets};
use super::{ActionBars, PART, vocations};
use crate::layouts::Layouts;
use crate::stage::Stage;

const AUTO: &str = "options.auto-preset";
/// What the layout of a character has in the place of the buttons.
const PRESET: &str = "preset";

impl ActionBars {
    /// Reads what the character has, and gives it a preset.
    pub(super) fn choose_first(&mut self, stage: &Stage, layouts: &Layouts) {
        let kept = layouts.read(PART);
        self.presets = Presets::open(layouts.shared());
        self.board = kept.as_ref().map(Board::read).unwrap_or_default();
        self.given = None;
        let own = layouts.character();
        let of_name = self.presets.get(own).filter(|_| stage.is_true(AUTO)).map(|preset| preset.name.clone());
        let chosen = kept.as_ref().and_then(|kept| kept.get(PRESET)?.as_str().map(str::to_owned));
        let received = kept.and_then(|kept| self.receive_own(&kept, own));
        let chosen = chosen.filter(|name| self.presets.get(name).is_some());
        if let Some(name) = of_name.or(received.clone()).or(chosen) {
            self.adopt(&name);
            if received.is_some() {
                self.keep_look(layouts);
            }
        } else {
            self.given = Some(0);
            self.adopt(vocations::name(0));
        }
    }

    /// Before there were presets, each character had its own buttons. They become the preset with its name.
    fn receive_own(&mut self, kept: &Toml, own: &str) -> Option<String> {
        let kept = kept.as_table().filter(|kept| kept.contains_key("buttons"))?;
        let names = std::iter::once(own.to_owned()).chain((2..10).map(|number| format!("{own} {number}")));
        names.into_iter().find(|name| self.presets.add(Preset::read(name, kept)))
    }

    /// Uses the buttons and the keys of a preset. Without it, the ones of the first one that there is.
    pub(super) fn adopt(&mut self, name: &str) {
        let Some(preset) = self.presets.get(name).or(self.presets.all().first()) else { return };
        self.preset.clone_from(&preset.name);
        self.board.buttons.clone_from(&preset.buttons);
        self.board.keys.clone_from(&preset.keys);
        (self.opened, self.held) = (None, None);
        self.changes += 1;
        self.is_stale = true;
    }

    /// As `adopt`, when it is the player who chooses it.
    pub(super) fn choose(&mut self, name: &str, layouts: &Layouts) {
        self.adopt(name);
        self.given = None;
        self.keep_look(layouts);
    }

    /// Goes to the preset after this one or before it, and says what to tell the player.
    pub fn choose_beside(&mut self, is_after: bool, stage: &Stage, layouts: &Layouts) -> Option<String> {
        let name = self.presets.beside(&self.preset, is_after).filter(|name| *name != self.preset)?.to_owned();
        self.choose(&name, layouts);
        Some(stage.interface.translate("hotkeys.switched", &[("name", name.into())]))
    }

    /// Writes down what the player changed in the buttons or in the keys.
    pub(super) fn keep(&mut self, layouts: &Layouts) {
        self.given = None;
        self.changes += 1;
        let (buttons, keys) = (self.board.buttons.clone(), self.board.keys.clone());
        self.presets.put(Preset { name: self.preset.clone(), buttons, keys });
        self.keep_look(layouts);
    }

    /// Writes down which bars are seen and which preset they have.
    pub(super) fn keep_look(&mut self, layouts: &Layouts) {
        self.is_stale = true;
        let mut kept = self.board.kept();
        // Who never chose one has the one of its vocation, which may be another later.
        if let Some(table) = kept.as_table_mut().filter(|_| self.given.is_none()) {
            table.insert(PRESET.into(), self.preset.clone().into());
        }
        layouts.keep(PART, Some(kept));
    }

    /// Shows a bar or hides it. One of a side that is not seen brings the side back.
    pub fn toggle_bar(&mut self, bar: u8, stage: &mut Stage, layouts: &Layouts) {
        let side = Side::of(bar);
        if !(1..=BARS).contains(&bar) {
            return;
        }
        if self.board.hidden.remove(&side) || !self.board.shown.remove(&bar) {
            self.board.shown.insert(bar);
        }
        self.show_others(stage, layouts);
    }

    /// Shows the bars of a side or hides them.
    pub fn toggle_side(&mut self, side: u8, stage: &mut Stage, layouts: &Layouts) {
        let Some(side) = Side::ALL.into_iter().nth(side.into()) else { return };
        if !self.board.hidden.remove(&side) {
            self.board.hidden.insert(side);
        }
        self.show_others(stage, layouts);
    }

    fn show_others(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.opened = None;
        self.changes += 1;
        self.tell_options(stage);
        self.keep_look(layouts);
    }

    /// The vocation is only known some time after the character enters.
    pub(super) fn follow_vocation(&mut self, vocation: u8) {
        if self.given.is_some_and(|given| given != vocation) {
            self.given = Some(vocation);
            self.adopt(vocations::name(vocation));
        }
    }

    /// The names of the presets, for the options.
    pub(super) fn preset_names(&self) -> Value {
        Value::List(self.presets.names().map(Value::from).collect())
    }
}
