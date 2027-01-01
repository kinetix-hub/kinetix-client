// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The last deaths of the character, and the players that it killed.

use kinetix_protocol::{Death, Victory, VictoryKind};
use kinetix_ui::Value;

use super::number;
use crate::clock::moment;

/// One page of a list that the server keeps.
#[derive(Default)]
pub struct History {
    page: u16,
    pages: u16,
    lines: Vec<Value>,
    /// Another page was asked for.
    pub is_turning: bool,
}

impl History {
    pub fn hear(&mut self, page: u16, pages: u16, lines: Vec<Value>) {
        *self = Self { page, pages, lines, is_turning: false };
    }

    /// The page that is so many after this one.
    pub fn turned(&self, step: f64) -> Option<u16> {
        let page = if step < 0.0 { self.page.checked_sub(1)? } else { self.page.checked_add(1)? };
        (1..=self.pages).contains(&page).then_some(page)
    }

    pub fn shown(&self) -> Value {
        Value::map([
            ("lines", Value::List(self.lines.clone())),
            ("page", number(self.page.max(1))),
            ("pages", number(self.pages.max(1))),
            ("is-first", (self.is_turning || self.turned(-1.0).is_none()).into()),
            ("is-last", (self.is_turning || self.turned(1.0).is_none()).into()),
        ])
    }
}

pub fn deaths(lines: &[Death]) -> Vec<Value> {
    let line =
        |death: &Death| Value::map([("at", moment(death.at.into()).into()), ("text", death.cause.as_str().into())]);
    lines.iter().map(line).collect()
}

pub fn kills(lines: &[Victory]) -> Vec<Value> {
    let line = |kill: &Victory| {
        let kind = match kill.kind {
            VictoryKind::Justified => "justified",
            VictoryKind::Unjustified => "unjustified",
            VictoryKind::GuildWar => "guild-war",
            VictoryKind::Assisted => "assisted",
            VictoryKind::Arena => "arena",
        };
        Value::map([("at", moment(kill.at.into()).into()), ("text", kill.about.as_str().into()), ("kind", kind.into())])
    };
    lines.iter().map(line).collect()
}
