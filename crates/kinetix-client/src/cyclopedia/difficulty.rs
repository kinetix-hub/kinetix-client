// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How hard the fight with a boss will be. The server asks it of the whole team, and closes the window for all.

use std::time::{Duration, Instant};

use kinetix_assets::Races;
use kinetix_protocol::{BeastRequest, Difficulty, DifficultyNews, DifficultyQuestion};
use kinetix_ui::Value;

use super::{bestiary, number, put};
use crate::dragon;
use crate::stage::Stage;

const WINDOW: &str = "boss-difficulty";
const DATA: &str = "boss-difficulty";
const CHOICE: &str = "boss-difficulty-choice";
/// The fire at the sides of the boss.
const FLAMES: u64 = 9;
const FLAME: Duration = Duration::from_millis(100);
/// The one at the right is ahead, so that they are not the same.
const AHEAD: u64 = 6;
/// The official client waits a little before it tells of a change, as each step of the number is one.
// ASSUMED(15.40): for how long.
const SETTLES: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct BossDifficulty {
    question: Option<DifficultyQuestion>,
    /// It is another question, and begins again.
    is_new: bool,
    /// What is chosen is no longer what the window shows.
    is_changed: bool,
    is_open: bool,
    began_at: Option<Instant>,
    /// The last one that the leader was seen to choose.
    level: u16,
    tells_at: Option<Instant>,
    wake_at: Option<Instant>,
}

impl BossDifficulty {
    pub fn hear(&mut self, news: &DifficultyNews) {
        match news {
            DifficultyNews::Asked(question) => {
                self.question = Some((**question).clone());
                self.is_new = true;
            }
            DifficultyNews::Changed(chosen) => {
                if let Some(question) = &mut self.question {
                    question.chosen = chosen.clone();
                    self.is_changed = true;
                }
            }
            DifficultyNews::Closed => self.question = None,
        }
    }

    /// Nothing of a question stays for the next one.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        *self = Self::default();
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.wake_at
    }

    pub fn update(&mut self, now: Instant, races: &Races, stage: &mut Stage) -> Option<BeastRequest> {
        let Some(question) = &self.question else {
            if self.is_open {
                self.close(stage);
            }
            return None;
        };
        let number = question.number;
        if std::mem::take(&mut self.is_new) {
            (self.level, self.began_at, self.tells_at) = (question.chosen.level, Some(now), None);
            stage.change(DATA, shown(question, races));
            stage.change(CHOICE, Value::map([("level", u32::from(self.level).into())]));
            if !self.is_open {
                stage.open_window(WINDOW);
            }
            (self.is_open, self.is_changed) = (true, false);
        } else if !stage.interface.is_open(WINDOW) {
            // The player closed it, which gives up the fight.
            self.close(stage);
            return Some(BeastRequest::LeaveBoss(number));
        }
        if std::mem::take(&mut self.is_changed) {
            for (name, value) in changing(&question.chosen) {
                put(stage, &format!("{DATA}.{name}"), value);
            }
        }
        let request = if question.leads { self.choose(now, stage) } else { None };
        let answer = format!("{CHOICE}.answer");
        let is_left = stage.text(&answer) == "leave";
        put(stage, &answer, Value::Nil);
        if is_left {
            self.close(stage);
            return Some(BeastRequest::LeaveBoss(number));
        }
        self.animate(now, stage);
        request
    }

    /// What who leads does with it.
    fn choose(&mut self, now: Instant, stage: &Stage) -> Option<BeastRequest> {
        let question = self.question.as_ref()?;
        let number = question.number;
        let most = question.most.max(question.least);
        let chosen = stage.number(&format!("{CHOICE}.level")).map_or(self.level, |level| level as u16);
        let level = chosen.clamp(question.least, most);
        if level != self.level {
            (self.level, self.tells_at) = (level, Some(now + SETTLES));
        }
        if stage.text(&format!("{CHOICE}.answer")) == "fight" {
            self.tells_at = None;
            return Some(BeastRequest::FightBoss { question: number, level });
        }
        self.tells_at.take_if(|at| *at <= now)?;
        Some(BeastRequest::ChooseDifficulty { question: number, level })
    }

    fn animate(&mut self, now: Instant, stage: &mut Stage) {
        let passed = now.saturating_duration_since(*self.began_at.get_or_insert(now));
        let (dragon, left) = dragon::picture(passed);
        let step = passed.as_millis() as u64 / FLAME.as_millis() as u64;
        let flame = |step: u64| Value::from((step % FLAMES) as u32);
        put(stage, &format!("{DATA}.dragon"), dragon.into());
        put(stage, &format!("{DATA}.flames"), Value::map([("left", flame(step)), ("right", flame(step + AHEAD))]));
        let to_next = FLAME - Duration::from_millis(passed.as_millis() as u64 % FLAME.as_millis() as u64);
        self.wake_at = [Some(now + left.min(to_next)), self.tells_at].into_iter().flatten().min();
    }
}

fn changing(chosen: &Difficulty) -> [(&'static str, Value); 3] {
    let texts = |texts: &[String]| Value::List(texts.iter().map(|text| text.as_str().into()).collect());
    [("level", number(chosen.level)), ("against", texts(&chosen.against)), ("rewards", texts(&chosen.rewards))]
}

fn shown(question: &DifficultyQuestion, races: &Races) -> Value {
    let race = races.find(question.race);
    let player = |(place, name): (u32, &String)| Value::map([("place", place.into()), ("name", name.as_str().into())]);
    // At most two places after the point, and none that says nothing.
    let luck = (f64::from(question.luck_bonus) / 10.0).round() / 100.0;
    let steady = [
        ("name", race.map_or("", |race| &*race.name).into()),
        ("look", bestiary::look(race, false)),
        ("leads", question.leads.into()),
        ("least", number(question.least)),
        ("most", number(question.most.max(question.least))),
        ("own-most", number(question.own_most)),
        ("luck", format!("{luck}%").as_str().into()),
        ("team", Value::List((1..).zip(&question.team).map(player).collect())),
    ];
    let changing = changing(&question.chosen);
    Value::Map(steady.into_iter().chain(changing).map(|(name, value)| (name.to_owned(), value)).collect())
}
