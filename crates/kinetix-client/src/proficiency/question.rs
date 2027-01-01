// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked before perks are saved, changed or lost.

use kinetix_protocol::PerkWork;
use kinetix_ui::Value;

use super::words::Words;

pub const QUESTION: &str = "proficiency-question";

/// What the player was doing when it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// The picks would be lost with the window.
    Close,
    /// Or with another weapon.
    Change(u16),
    Work {
        weapon: u16,
        perk: (u8, u8),
        work: PerkWork,
        /// How much it takes, and whether of orbs.
        price: Option<(u64, bool)>,
    },
}

impl Question {
    fn key(self) -> &'static str {
        match self {
            Self::Close | Self::Change(_) => "save",
            Self::Work { work, .. } => match work {
                PerkWork::Shape => "modify",
                PerkWork::Refine => "refine",
                PerkWork::Maximise => "maximise",
                PerkWork::Reshape => "reshape",
                PerkWork::Take(_) => "take",
                PerkWork::Clear => "clear",
            },
        }
    }

    /// The first button is for Enter and the last one for Esc.
    pub fn told(self, words: &Words<'_>) -> Value {
        let key = self.key();
        let text = |part: &str| words.text(&format!("question.{key}{part}"));
        let answer = |name: &'static str| {
            Value::map([
                ("name", name.into()),
                ("text", words.interface.translate(&format!("common.{name}"), &[]).into()),
            ])
        };
        let price = match self {
            Self::Work { price, .. } => price,
            _ => None,
        };
        Value::map([
            ("title", text("").into()),
            ("text", if price.is_none() { text("-text") } else { String::new() }.into()),
            ("before", if price.is_some() { text("-before") } else { String::new() }.into()),
            ("after", if price.is_some() { text("-after") } else { String::new() }.into()),
            ("amount", price.map_or(Value::Nil, |(amount, _)| words.interface.number(amount as f64).into())),
            ("coin", if price.is_some_and(|(_, with_orbs)| with_orbs) { "lunar-orbs" } else { "dust" }.into()),
            ("answers", Value::List([answer("yes"), answer("no")].into())),
        ])
    }
}
