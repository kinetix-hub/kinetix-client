// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about guilds: a word and its parts, with a tab between them.

/// The server refuses what has more or fewer parts than it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildRequest(String);

impl GuildRequest {
    pub fn new(what: &str) -> Self {
        Self(what.to_owned())
    }

    #[must_use]
    pub fn number(mut self, number: impl Into<u64>) -> Self {
        self.0.push('\t');
        self.0.push_str(&number.into().to_string());
        self
    }

    #[must_use]
    pub fn flag(self, is_on: bool) -> Self {
        self.number(u8::from(is_on))
    }

    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.0.push('\t');
        for letter in text.chars() {
            match letter {
                '\r' => {}
                '\n' => self.0.push_str("\\n"),
                '\t' => self.0.push_str("\\t"),
                '\\' => self.0.push_str("\\\\"),
                letter => self.0.push(letter),
            }
        }
        self
    }

    /// As it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
