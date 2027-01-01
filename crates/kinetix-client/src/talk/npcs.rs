// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is said between the character and NPCs, for the window of the talk. It also stays in the chat.
// ASSUMED(15.40): the official client has a channel only for this, and nothing says that the other ones lose it.

use kinetix_protocol::{Message, Speech};
use kinetix_state::{Line, Time, Tint, Words};
use kinetix_ui::Value;

use super::written;
use crate::options::Log;
use crate::stage::Stage;

const MOST_LINES: usize = 1_000;
/// Of what NPCs say.
const MODES: [u8; 2] = [10, 11];

#[derive(Default)]
pub struct NpcLines {
    last: u64,
    /// What the window does not have yet, and whether its words can be pressed.
    new: Vec<(Line, bool)>,
}

impl NpcLines {
    pub fn hear(&mut self, message: &Message, time: Time) {
        if let Message::Speech(Speech { mode, who, text, .. }) = message
            && MODES.contains(mode)
        {
            // Here the words that it answers to keep their marks.
            let words = Words::Said { who: who.clone(), level: 0, text: text.clone() };
            self.add(words, Tint::LightBlue, time, true);
        }
    }

    /// The server does not say it back.
    pub fn say(&mut self, who: &str, level: u16, text: String, time: Time) {
        self.add(Words::Said { who: who.to_owned(), level, text }, Tint::Blue, time, false);
    }

    fn add(&mut self, words: Words, tint: Tint, time: Time, has_links: bool) {
        self.last += 1;
        if self.new.len() < MOST_LINES {
            self.new.push((Line { number: self.last, time, tint, words }, has_links));
        }
    }

    pub fn show(&mut self, log: &Log, stage: &mut Stage) {
        for (line, has_links) in self.new.drain(..) {
            let mut line = written(&line, log, &stage.interface);
            if let Value::Map(parts) = &mut line {
                parts.insert("links".into(), Value::Bool(has_links));
            }
            stage.push("npc.lines", line, MOST_LINES);
        }
    }
}
