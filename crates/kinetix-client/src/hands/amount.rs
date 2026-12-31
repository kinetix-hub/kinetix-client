// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that asks how many of a pile are moved.

use std::time::{Duration, Instant};

use kinetix_protocol::{Order, Spot};
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use super::{Found, Held};
use crate::stage::Stage;

pub const WINDOW: &str = "move-amount";
const CHOSEN: &str = "move-amount.chosen";
/// Digits typed one after the other make one number until this passes.
const TYPING: Duration = Duration::from_millis(500);

pub struct Amount {
    what: Found,
    to: Spot,
    most: u8,
    chosen: u8,
    /// The digits, and when the last one was typed.
    typed: Option<(u32, Instant)>,
}

impl Amount {
    /// Begins with all of them.
    pub fn ask(what: Found, to: Spot, most: u8, stage: &mut Stage) -> Self {
        let asked = Self { what, to, most, chosen: most, typed: None };
        stage.change("move-amount.most", u32::from(most).into());
        stage.change("move-amount.item.id", u32::from(what.target.id).into());
        asked.show(stage);
        stage.open_window(WINDOW);
        asked
    }

    pub fn close(stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(WINDOW, Value::Nil);
    }

    pub fn order(&self) -> Order {
        Order::Move { what: self.what.target, to: self.to, amount: self.chosen }
    }

    fn show(&self, stage: &mut Stage) {
        let place = f64::from(self.chosen.saturating_sub(1)) / f64::from(self.most.saturating_sub(1).max(1)) * 100.0;
        stage.change(CHOSEN, u32::from(self.chosen).into());
        stage.change("move-amount.item.amount", u32::from(self.chosen).into());
        stage.change("move-amount.place", place.into());
    }

    fn choose(&mut self, number: i64, stage: &mut Stage) {
        let number = number.clamp(1, self.most.into()) as u8;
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
                let typed = (before * 10 + digit as u32).min(1000);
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
