// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window of who is the best at each thing.

mod shown;
#[cfg(test)]
mod tests;

use kinetix_protocol::{HighscoreRequest, Highscores, Message, Order};
use kinetix_ui::Value;

use crate::stage::Stage;
use shown::{CATEGORIES, KINDS, PROTECTIONS, VOCATIONS};

pub const WINDOW: &str = "highscores";
const DATA: &str = "highscores";
/// What the player chooses in the window.
const CHOICE: &str = "highscore-choice";
/// Stands for the world of the character, whose name is not known before the answer.
const OWN_WORLD: &str = "OWN";
const EVERYONE: i32 = -1;
const EVERY_WORLD: i8 = -1;
/// As many as there is room for.
const ROWS: u8 = 20;

#[derive(Default)]
pub struct Ranks {
    page: Option<Box<Highscores>>,
    is_waiting: bool,
    was_open: bool,
    is_stale: bool,
    /// What the player chose has to be what was answered.
    is_answered: bool,
    language: String,
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

impl Ranks {
    pub fn hear(&mut self, message: &Message) {
        if let Message::Highscores(page) = message {
            self.page.clone_from(page);
            (self.is_waiting, self.is_stale, self.is_answered) = (false, true, true);
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for data in [DATA, CHOICE] {
            stage.change(data, Value::Nil);
        }
        stage.close(WINDOW);
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: u32, stage: &mut Stage) -> Option<Order> {
        let is_open = stage.interface.is_open(WINDOW);
        let opens = is_open && !self.was_open;
        self.was_open = is_open;
        if !is_open {
            return None;
        }
        if self.language != stage.interface.language() {
            stage.interface.language().clone_into(&mut self.language);
            (self.is_stale, self.is_answered) = (true, self.page.is_some());
        }
        let request = if opens { Some(first()) } else { self.obey(stage) };
        if request.is_some() {
            (self.is_waiting, self.is_stale) = (true, true);
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(now, stage);
        }
        request.map(Order::Highscores)
    }

    fn obey(&self, stage: &mut Stage) -> Option<HighscoreRequest> {
        let turn = take(stage, "turn")?;
        let page = self.page.as_ref().filter(|_| !self.is_waiting)?;
        let turned = match turn.to_string().as_str() {
            "own" => {
                // The official client asks for it among all kinds of worlds, whatever is marked.
                let chosen = chosen(page, None, stage);
                return Some(HighscoreRequest { kinds: Vec::new(), protection: EVERY_WORLD, ..chosen });
            }
            "submit" | "first" => 1,
            "less" => page.page.saturating_sub(1).max(1),
            "more" => page.page.saturating_add(1).min(page.pages.max(1)),
            "last" => page.pages.max(1),
            _ => return None,
        };
        Some(chosen(page, Some(turned), stage))
    }

    fn show(&mut self, now: u32, stage: &mut Stage) {
        // While the first answer does not come, there is something to wait for.
        let has_any = self.page.is_some() || self.is_waiting;
        let page = self.page.clone().unwrap_or_default();
        let mut shown = shown::page(&page, now, &stage.interface);
        shown.extend([("has-any", has_any.into()), ("is-waiting", self.is_waiting.into())]);
        if self.is_waiting {
            shown.extend([("is-first", true.into()), ("is-last", true.into())]);
        }
        stage.change(DATA, Value::map(shown));
        if std::mem::take(&mut self.is_answered) {
            let choice = shown::choice(&page, &stage.interface);
            stage.change(CHOICE, choice);
        }
    }
}

/// What is asked for when the window opens: the whole world of the character.
fn first() -> HighscoreRequest {
    HighscoreRequest {
        page: Some(1),
        category: 0,
        vocation: EVERYONE,
        world: OWN_WORLD.to_owned(),
        kinds: Vec::new(),
        protection: EVERY_WORLD,
        rows: ROWS,
    }
}

/// What the player chose in the window. What is not known there stays as it was answered.
fn chosen(of: &Highscores, page: Option<u16>, stage: &Stage) -> HighscoreRequest {
    let text = |name: &str| stage.text(&format!("{CHOICE}.{name}"));
    let (vocation, category, protection) = (text("vocation"), text("category"), text("protection"));
    let vocations = shown::named(&of.vocations, VOCATIONS, &stage.interface);
    let categories = shown::named(&of.categories, CATEGORIES, &stage.interface);
    let is_marked = |name: &str| stage.is_true(&format!("{CHOICE}.kinds.{name}"));
    let kinds = (0..).zip(KINDS).filter(|(_, name)| is_marked(name));
    HighscoreRequest {
        page,
        category: categories.iter().find(|(_, name)| *name == category).map_or(of.category, |(number, _)| *number),
        vocation: vocations.iter().find(|(_, name)| *name == vocation).map_or(of.vocation, |(number, _)| *number),
        world: text("world"),
        kinds: kinds.map(|(number, _)| number).collect(),
        protection: (EVERY_WORLD..).zip(PROTECTIONS).find(|(_, name)| *name == protection).map_or(-1, |(it, _)| it),
        rows: ROWS,
    }
}
