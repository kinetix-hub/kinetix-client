// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that asks how many of a pile are moved, or go to the stash and back.

use std::time::{Duration, Instant};

use kinetix_protocol::{Order, Spot, Stow, Target};
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use super::Held;
use crate::stage::Stage;

pub const WINDOW: &str = "move-amount";
const CHOSEN: &str = "move-amount.chosen";
/// Digits typed one after the other make one number until this passes.
const TYPING: Duration = Duration::from_millis(500);

/// What is done with so many of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Move {
        what: Target,
        to: Spot,
    },
    Stow(Target),
    /// Takes them out of the stash.
    TakeOut(u16),
}

pub struct Amount {
    purpose: Purpose,
    most: u32,
    chosen: u32,
    /// The digits, and when the last one was typed.
    typed: Option<(u32, Instant)>,
}

impl Amount {
    /// Begins with all of them.
    pub fn ask(purpose: Purpose, most: u32, stage: &mut Stage) -> Self {
        let asked = Self { purpose, most, chosen: most, typed: None };
        let (name, id) = match purpose {
            Purpose::Move { what, .. } => ("move", what.id),
            Purpose::Stow(what) => ("stow", what.id),
            Purpose::TakeOut(id) => ("retrieve", id),
        };
        stage.change("move-amount.purpose", name.into());
        stage.change("move-amount.most", most.into());
        stage.change("move-amount.item.id", u32::from(id).into());
        asked.show(stage);
        stage.open_window(WINDOW);
        asked
    }

    pub fn close(stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(WINDOW, Value::Nil);
    }

    pub fn order(&self) -> Order {
        // Only the stash gives more than what fits in a byte.
        let few = u8::try_from(self.chosen).unwrap_or(u8::MAX);
        match self.purpose {
            Purpose::Move { what, to } => Order::Move { what, to, amount: few },
            Purpose::Stow(what) => Order::Stow { what, how: Stow::Amount(few) },
            Purpose::TakeOut(id) => Order::TakeFromStash { id, amount: self.chosen },
        }
    }

    fn show(&self, stage: &mut Stage) {
        stage.change(CHOSEN, self.chosen.into());
        // The picture of a pile does not change after this.
        stage.change("move-amount.item.amount", self.chosen.min(100).into());
        stage.change("move-amount.item.count", self.chosen.into());
    }

    fn choose(&mut self, number: i64, stage: &mut Stage) {
        let number = number.clamp(1, self.most.into()) as u32;
        if number != self.chosen {
            self.chosen = number;
            self.show(stage);
        }
    }

    /// Follows the slider.
    pub fn update(&mut self, stage: &mut Stage) {
        if let Ok(number) = stage.text(CHOSEN).parse::<f64>() {
            self.choose(number.round() as i64, stage);
        }
    }

    pub fn key(&mut self, code: KeyCode, held: Held, stage: &mut Stage) {
        let step = match held {
            Held { ctrl: true, .. } => 100,
            Held { shift: true, .. } => 10,
            _ => 1,
        };
        let now = i64::from(self.chosen);
        let digit = DIGITS.iter().position(|keys| keys.contains(&code));
        match (code, digit) {
            (KeyCode::ArrowLeft, _) => self.choose(now - step, stage),
            (KeyCode::ArrowRight, _) => self.choose(now + step, stage),
            (KeyCode::PageDown, _) => self.choose(now - 10, stage),
            (KeyCode::PageUp, _) => self.choose(now + 10, stage),
            (_, Some(digit)) => {
                let before = self.typed.filter(|(_, at)| at.elapsed() < TYPING).map_or(0, |(typed, _)| typed);
                let typed = (before * 10 + digit as u32).min(100_000);
                self.typed = Some((typed, Instant::now()));
                self.choose(typed.into(), stage);
            }
            _ => {}
        }
    }
}

const DIGITS: [[KeyCode; 2]; 10] = [
    [KeyCode::Digit0, KeyCode::Numpad0],
    [KeyCode::Digit1, KeyCode::Numpad1],
    [KeyCode::Digit2, KeyCode::Numpad2],
    [KeyCode::Digit3, KeyCode::Numpad3],
    [KeyCode::Digit4, KeyCode::Numpad4],
    [KeyCode::Digit5, KeyCode::Numpad5],
    [KeyCode::Digit6, KeyCode::Numpad6],
    [KeyCode::Digit7, KeyCode::Numpad7],
    [KeyCode::Digit8, KeyCode::Numpad8],
    [KeyCode::Digit9, KeyCode::Numpad9],
];
