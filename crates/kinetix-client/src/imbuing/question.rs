// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player is asked before gold is spent at the shrine, and what came of it.

use kinetix_ui::Value;

use crate::stage::Stage;

pub const WINDOW: &str = "imbuing-question";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    Imbue {
        name: String,
        price: u32,
    },
    Clear {
        name: String,
        price: u32,
    },
    /// Only what the server said.
    Told(String),
}

impl Question {
    pub fn open(self, stage: &mut Stage) {
        let (about, name, price, text) = match self {
            Self::Imbue { name, price } => ("imbue", name, price, String::new()),
            Self::Clear { name, price } => ("clear", name, price, String::new()),
            Self::Told(text) => ("told", String::new(), 0, text),
        };
        let question =
            [("about", about.into()), ("name", name.into()), ("price", price.into()), ("text", Value::Text(text))];
        stage.change(WINDOW, Value::map(question));
        stage.open_window(WINDOW);
    }
}
