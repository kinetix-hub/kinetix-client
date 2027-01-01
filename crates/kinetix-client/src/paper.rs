// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where a book, a letter or a sign is read and written, the lists of names of a house and the message of a
//! guild.

use std::time::Instant;

use kinetix_assets::{Appearances, Writing};
use kinetix_protocol::{Message, Order, Paper};
use kinetix_script::GameCommand;
use kinetix_ui::Value;

use crate::inventory::{Left, described};
use crate::stage::Stage;

const WINDOW: &str = "paper";
const DATA: &str = "paper";
const TEXT: &str = "paper-text";
/// The server does not say how long a list can be.
const MOST_IN_LIST: u32 = 1999;
const MOST_IN_GUILD_MESSAGE: u32 = 255;
/// ASSUMED(15.40): a letter that was sent. The official warns of it, and its program does not show the number.
const SENT_LETTER: u16 = 3506;

/// What is open, and where what is written goes.
#[derive(Debug, Clone, PartialEq)]
enum Sheet {
    Paper(Box<Paper>),
    Names { kind: u8, number: u32, text: String },
    Guild(String),
}

#[derive(Default)]
pub struct Papers {
    sheet: Option<Sheet>,
    is_new: bool,
    can_write: bool,
}

impl Papers {
    pub fn hear(&mut self, message: &Message) {
        let sheet = match message {
            Message::Paper(paper) => Sheet::Paper(paper.clone()),
            Message::NameList { kind, number, text } => {
                Sheet::Names { kind: *kind, number: *number, text: text.clone() }
            }
            Message::GuildMessage(text) => Sheet::Guild(text.clone()),
            _ => return,
        };
        (self.sheet, self.is_new) = (Some(sheet), true);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        for data in [DATA, TEXT] {
            stage.change(data, Value::Nil);
        }
        *self = Self::default();
    }

    /// Sends what was written. `None` when it is not about this.
    pub fn order_of(&mut self, command: GameCommand, stage: &mut Stage) -> Option<Order> {
        if command != GameCommand::WriteText || !self.can_write {
            return None;
        }
        let text = stage.text(TEXT);
        let sheet = self.sheet.take()?;
        self.close(stage);
        Some(match sheet {
            Sheet::Paper(paper) => Order::WritePaper { number: paper.number, text },
            Sheet::Names { kind, number, .. } => Order::WriteNames { kind, number, text },
            Sheet::Guild(_) => Order::WriteGuildMessage(text),
        })
    }

    pub fn update(&mut self, files: &Appearances, stage: &mut Stage) {
        if !std::mem::take(&mut self.is_new) {
            // Closing the window is giving up, which the server does not need to know.
            if self.sheet.is_some() && !stage.interface.is_open(WINDOW) {
                self.close(stage);
            }
            return;
        }
        let Some(sheet) = &self.sheet else { return };
        let (text, shown) = match sheet {
            Sheet::Paper(paper) => {
                self.can_write = is_writable(paper, files);
                (&paper.text, of_paper(paper, self.can_write, files))
            }
            Sheet::Names { text, .. } => {
                self.can_write = true;
                let parts = [("title", "edit-list".into()), ("about", "one-per-line".into())];
                let more = [("writable", true.into()), ("most", MOST_IN_LIST.into())];
                (text, Value::map(parts.into_iter().chain(more)))
            }
            Sheet::Guild(text) => {
                self.can_write = true;
                // The official says nothing over this one.
                let parts = [("title", "edit-text".into()), ("writable", true.into())];
                (text, Value::map(parts.into_iter().chain([("most", MOST_IN_GUILD_MESSAGE.into())])))
            }
        };
        // An old text may end its lines with two letters.
        stage.change(TEXT, text.replace('\r', "").as_str().into());
        stage.change(DATA, shown);
        stage.open_window(WINDOW);
    }
}

/// The server sends the same for what is only read, so the files of the game say it, as in the official client.
fn is_writable(paper: &Paper, files: &Appearances) -> bool {
    match files.object(paper.item.id).map(|object| object.writing).unwrap_or_default() {
        Writing::Always => true,
        Writing::Once => paper.text.is_empty(),
        Writing::Never => false,
    }
}

fn of_paper(paper: &Paper, can_write: bool, files: &Appearances) -> Value {
    let (has_writer, now) = (!paper.writer.is_empty(), Instant::now());
    let about = match (paper.text.is_empty(), can_write, has_writer, paper.date.is_empty()) {
        (true, true, ..) => "empty-writable",
        (true, false, ..) => "empty",
        (false, _, false, _) => "no-writer",
        (false, _, true, true) => "writer",
        (false, _, true, false) => "writer-and-date",
    };
    Value::map([
        ("title", if can_write { "edit-text" } else { "show-text" }.into()),
        ("about", about.into()),
        ("writer", paper.writer.as_str().into()),
        ("date", paper.date.as_str().into()),
        ("item", described(&(paper.item.clone(), now), files, now, Left::None)),
        ("writable", can_write.into()),
        ("can-write-more", can_write.into()),
        ("most", u32::from(paper.most).into()),
        ("is-letter", (has_writer && paper.item.id == SENT_LETTER).into()),
        ("was-traded", paper.was_traded.into()),
    ])
}

#[cfg(test)]
mod tests;
