// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked before a reward is taken, or why it cannot be.

use kinetix_ui::Value;

use crate::stage::Stage;

pub const QUESTION: &str = "reward-question";

/// What is done when the player agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The server warned of something.
    Anyway,
    /// With one of the accesses, far from a shrine.
    Paying,
    OfCalendar(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// In the words of the server, as the next one.
    Warning(String),
    Refused(String),
    /// How many accesses there are.
    Access(u64),
    /// The day, and how many cards would be lost.
    Wildcards(u8, u64),
    Replaces(u8),
}

impl Question {
    pub fn agreed(&self) -> Option<Asked> {
        match self {
            Self::Warning(_) => Some(Asked::Anyway),
            Self::Refused(_) | Self::Access(0) => None,
            Self::Access(_) => Some(Asked::Paying),
            Self::Wildcards(day, _) | Self::Replaces(day) => Some(Asked::OfCalendar(*day)),
        }
    }

    pub fn open(&self, stage: &mut Stage) {
        // The name of the title and of the text, and how the buttons are called.
        let (name, told, number, answers) = match self {
            Self::Warning(text) => ("warning", Some(text), 0, "ok-cancel"),
            Self::Refused(text) => ("refused", Some(text), 0, "ok"),
            Self::Access(0) => ("no-access", None, 0, "ok"),
            Self::Access(1) => ("last-access", None, 1, "ok-cancel"),
            Self::Access(amount) => ("access", None, *amount, "ok-cancel"),
            Self::Wildcards(_, cards) => ("wildcards", None, *cards, "yes-no"),
            Self::Replaces(_) => ("replaces", None, 0, "yes-no"),
        };
        let number = [("number", Value::Number(number as f64))];
        let text = match told {
            Some(text) => stage.interface.server_text(text),
            None => stage.interface.translate(&format!("rewards.questions.{name}"), &number),
        };
        let question = [("about", name.into()), ("text", text.into()), ("answers", answers.into())];
        stage.change(QUESTION, Value::map(question));
        stage.open_window(QUESTION);
    }
}
