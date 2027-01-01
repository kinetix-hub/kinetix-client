// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window of the Soulpit, where soulseals are paid to fight a creature.

#[cfg(test)]
mod tests;

use kinetix_assets::{Race, Races};
use kinetix_protocol::{Message, Order};
use kinetix_ui::{Interface, Value};
use winit::keyboard::KeyCode;

use crate::cyclopedia::bestiary::{DIFFICULTIES, look, name};
use crate::game::Game;
use crate::stage::Stage;

const WINDOW: &str = "soulseals";
/// What is shown.
const DATA: &str = "soulseals";
/// What the player chose or pressed.
const CHOICE: &str = "soulseals-choice";
const QUESTION: &str = "soulseals-question";
/// How the server numbers the soulseals of the character.
const SOULSEALS: u8 = 0x57;
/// The name of the choice where the difficulty does not matter.
const ANY: &str = "all";
/// Rarer creatures than the uncommon ones do not come to the Soulpit.
const RAREST: u8 = 1;
/// For each step of difficulty. The official client also has the prices in itself.
const PRICE: u64 = 10;

#[derive(Default)]
pub struct Soulseals {
    told: Option<Vec<u16>>,
    open: Option<Open>,
}

struct Open {
    /// Whose Animus Mastery the character has, in order.
    mastered: Vec<u16>,
    chosen: Option<u16>,
    /// In small letters.
    filter: String,
    difficulty: String,
    owned: u64,
    /// Who the player was asked about.
    asked: Option<u16>,
    is_stale: bool,
}

fn price(race: &Race) -> u64 {
    PRICE * (u64::from(race.difficulty) + 1)
}

fn number(amount: u64) -> Value {
    Value::Number(u32::try_from(amount).unwrap_or(u32::MAX).into())
}

impl Soulseals {
    /// The arrows go through the creatures while the pointer is over their list. Returns whether the key was for it.
    pub fn key(code: KeyCode, stage: &mut Stage) -> bool {
        let steps = match code {
            KeyCode::ArrowUp => -1.0,
            KeyCode::ArrowDown => 1.0,
            _ => return false,
        };
        if !stage.interface.is_open(WINDOW) || !stage.interface.is_pointed("#soulseals .soulseals-names") {
            return false;
        }
        let path = format!("{CHOICE}.steps");
        let before = stage.number(&path).unwrap_or_default();
        stage.change(&path, (before + steps).into());
        true
    }

    pub fn hear(&mut self, message: &Message) {
        if let Message::Soulseals(mastered) = message {
            self.told = Some(mastered.clone());
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        self.leave(stage);
        self.told = None;
    }

    fn leave(&mut self, stage: &mut Stage) {
        self.open = None;
        for window in [QUESTION, WINDOW] {
            stage.close(window);
        }
        for path in [DATA, CHOICE, QUESTION] {
            stage.change(path, Value::Nil);
        }
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, stage: &mut Stage) -> Option<Order> {
        let owned = game.state.resource(SOULSEALS);
        if let Some(mut mastered) = self.told.take() {
            mastered.sort_unstable();
            match &mut self.open {
                Some(open) => (open.mastered, open.is_stale) = (mastered, true),
                None => self.open = Some(begin(mastered, owned, stage)),
            }
        }
        let open = self.open.as_mut()?;
        if !stage.interface.is_open(WINDOW) {
            self.leave(stage);
            return None;
        }
        if let Some(race) = open.obey(&game.races, stage) {
            // The official client also closes it at once. What the server refuses is told in the chat.
            self.leave(stage);
            return Some(Order::FightInSoulpit(race));
        }
        if open.owned != owned {
            (open.owned, open.is_stale) = (owned, true);
        }
        if std::mem::take(&mut open.is_stale) {
            let shown = open.shown(&game.races, &stage.interface);
            stage.change(DATA, shown);
        }
        None
    }
}

fn begin(mastered: Vec<u16>, owned: u64, stage: &mut Stage) -> Open {
    let choice = [("search", "".into()), ("difficulty", ANY.into())];
    stage.change(CHOICE, Value::map(choice));
    stage.open_window(WINDOW);
    let (filter, difficulty) = (String::new(), ANY.to_owned());
    Open { mastered, chosen: None, filter, difficulty, owned, asked: None, is_stale: true }
}

impl Open {
    /// Does what the player asked for. Returns who is to be fought.
    fn obey(&mut self, races: &Races, stage: &mut Stage) -> Option<u16> {
        let filter = stage.text(&format!("{CHOICE}.search")).to_lowercase();
        let difficulty = stage.text(&format!("{CHOICE}.difficulty"));
        if (&self.filter, &self.difficulty) != (&filter, &difficulty) {
            (self.filter, self.difficulty, self.chosen, self.is_stale) = (filter, difficulty, None, true);
        }
        if let Some(race) = stage.take(&format!("{CHOICE}.race")).and_then(|race| race.number()) {
            (self.chosen, self.is_stale) = (Some(race as u16), true);
        }
        if let Some(steps) = stage.take(&format!("{CHOICE}.steps")).and_then(|steps| steps.number()) {
            self.step(steps as isize, races);
        }
        if stage.take(&format!("{CHOICE}.fight")).is_some()
            && let Some(race) = self.chosen.and_then(|race| races.find(race)).filter(|race| self.owned >= price(race))
        {
            self.asked = Some(race.number);
            let text = [("name", (&*race.name).into())];
            let text = stage.interface.translate("soulseals.sure", &text);
            stage.change(QUESTION, Value::map([("text", text.into()), ("price", number(price(race)))]));
            stage.open_window(QUESTION);
        }
        let has_agreed = stage.take(&format!("{CHOICE}.agreed")).is_some();
        if self.asked.is_some() && !stage.interface.is_open(QUESTION) {
            self.asked = None;
        }
        self.asked.filter(|_| has_agreed)
    }

    fn has_mastered(&self, race: &Race) -> bool {
        self.mastered.binary_search(&race.number).is_ok()
    }

    /// By their names, and after the others those with the Animus Mastery.
    fn listed<'a>(&self, races: &'a Races) -> Vec<&'a Race> {
        let difficulty = (0..).zip(DIFFICULTIES).find(|(_, name)| *name == self.difficulty).map(|(number, _)| number);
        let comes = |race: &&Race| {
            let is_there = !race.is_boss && race.rarity <= RAREST && usize::from(race.difficulty) < DIFFICULTIES.len();
            is_there && difficulty.is_none_or(|difficulty: u8| race.difficulty == difficulty)
        };
        let is_sought = |race: &&Race| race.name.to_lowercase().contains(&self.filter);
        let mut listed: Vec<_> = races.all().filter(comes).filter(is_sought).collect();
        listed.sort_by_cached_key(|race| (self.has_mastered(race), race.name.to_lowercase()));
        listed
    }

    fn step(&mut self, steps: isize, races: &Races) {
        let listed = self.listed(races);
        let at = listed.iter().position(|race| Some(race.number) == self.chosen);
        let next = at.map_or(0, |at| at.saturating_add_signed(steps).min(listed.len().saturating_sub(1)));
        self.chosen = listed.get(next).map(|race| race.number).or(self.chosen);
        self.is_stale = true;
    }

    fn shown(&self, races: &Races, interface: &Interface) -> Value {
        let rows = self.listed(races).into_iter().map(|race| {
            Value::map([
                ("race", u32::from(race.number).into()),
                ("name", name(Some(race), race.number)),
                ("look", look(Some(race), false)),
                ("price", interface.number(price(race) as f64).into()),
                ("is-mastered", self.has_mastered(race).into()),
                ("is-chosen", (self.chosen == Some(race.number)).into()),
            ])
        });
        let difficulties = std::iter::once(ANY).chain(DIFFICULTIES).map(Value::from);
        let chosen = self.chosen.and_then(|race| races.find(race));
        Value::map([
            ("rows", Value::List(rows.collect())),
            ("difficulties", Value::List(difficulties.collect())),
            ("owned", number(self.owned)),
            ("name", chosen.map_or(Value::Nil, |race| name(Some(race), race.number))),
            ("look", chosen.map_or(Value::Nil, |race| look(Some(race), false))),
            ("price", number(chosen.map_or(0, price))),
            ("can-fight", chosen.is_some_and(|race| self.owned >= price(race)).into()),
        ])
    }
}
