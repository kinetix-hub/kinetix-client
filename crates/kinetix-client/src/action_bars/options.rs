// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window with the options says about the bars. Which ones are seen belongs to the character, and is kept with
//! the bars.

use kinetix_ui::Value;

use super::ActionBars;
use super::board::{BARS, Board, Side};
use crate::layouts::Layouts;
use crate::stage::Stage;

const BARS_IN_OPTIONS: &str = "options.action-bars";
const FIRST_BARS: &str = "defaults.action-bars";

/// Each side, with the number of its bars from 1 to 3 and the one that each has among all.
fn described(board: &Board) -> Value {
    let sides = Side::ALL.map(|side| {
        let bars = (1..=BARS).filter(|&bar| Side::of(bar) == side).zip(1_u32..).map(|(bar, number)| {
            Value::map([
                ("bar", u32::from(bar).into()),
                ("number", number.into()),
                ("shown", board.shown.contains(&bar).into()),
                ("clear", false.into()),
            ])
        });
        Value::map([
            ("id", side.name().into()),
            ("all", (!board.hidden.contains(&side)).into()),
            ("bars", Value::List(bars.collect())),
        ])
    });
    Value::List(sides.into())
}

impl ActionBars {
    /// Another character has other bars.
    pub(super) fn tell_options(&mut self, stage: &mut Stage) {
        self.told = described(&self.board);
        stage.change(BARS_IN_OPTIONS, self.told.clone());
        stage.change(FIRST_BARS, described(&Board::default()));
    }

    /// How the buttons look, for every character.
    pub(super) fn follow_look(&mut self, stage: &Stage) {
        let (wanted, has_bar) = (stage.choices.buttons, stage.choices.waiting_bar);
        if (self.wanted, self.has_waiting_bar) != (wanted, has_bar) {
            (self.wanted, self.has_waiting_bar) = (wanted, has_bar);
            self.waited.clear();
            self.is_stale = true;
        }
    }

    /// Does what the player changed in the options.
    pub(super) fn follow_options(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let given = stage.value(BARS_IN_OPTIONS);
        if given == self.told {
            return;
        }
        let had = (self.board.shown.clone(), self.board.hidden.clone());
        for (place, side) in Side::ALL.into_iter().enumerate() {
            let Some(own) = given.get(&place.to_string()) else { continue };
            let is = |value: Option<&Value>| value.is_some_and(Value::is_true);
            if is(own.get("all")) {
                self.board.hidden.remove(&side);
            } else {
                self.board.hidden.insert(side);
            }
            let bars = (1..=BARS).filter(|&bar| Side::of(bar) == side);
            for (place, bar) in bars.enumerate() {
                let shown = own.get("bars").and_then(|bars| bars.get(&place.to_string())?.get("shown"));
                if is(shown) {
                    self.board.shown.insert(bar);
                } else {
                    self.board.shown.remove(&bar);
                }
            }
        }
        self.told = given;
        if had != (self.board.shown.clone(), self.board.hidden.clone()) {
            self.opened = None;
            self.changes += 1;
            self.keep_look(layouts);
        }
    }

    /// Takes away the actions of a bar.
    pub fn clear(&mut self, bar: u8, layouts: &Layouts) {
        self.board.clear(bar);
        self.opened = None;
        self.keep(layouts);
    }
}
