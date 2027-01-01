// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window with the quests that the character began. The missions that stay in sight are in `tracker`.

mod tracker;

use std::cmp::Ordering;
use std::time::Instant;

use kinetix_protocol::{Message, Mission, Order, Quest};
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use crate::layouts::Layouts;
use crate::stage::Stage;
use tracker::Tracker;

const WINDOW: &str = "quest-log";
const DATA: &str = "quests";
/// What the player does in both windows.
const CHOICE: &str = "quest-choice";
/// What the player chose, which stays for the next time.
const LAYOUT: &str = "layout.quests";
const PART: &str = "quests";
/// What can be turned in both windows, and how each one is at first.
const TURNS: [(&str, bool); 4] =
    [("shows-done", true), ("shows-hidden", false), ("follows-new", true), ("lets-go", true)];
const ORDERS: [&str; 4] = ["name", "name-backwards", "done-first", "done-last"];
/// More quests than the game has, for a file that somebody changed.
const MOST_MARKED: usize = 1000;

/// What decides which quests are seen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Given {
    search: String,
    order: String,
    shows_done: bool,
    shows_hidden: bool,
}

/// The server only tells about the quests when it is asked, and they stay here while the window is open.
#[derive(Default)]
pub struct Quests {
    tracker: Tracker,
    hidden: Vec<u16>,
    pinned: Vec<u16>,
    turned: [bool; 4],
    all: Vec<Quest>,
    /// Of the quest that is chosen.
    missions: Vec<Mission>,
    quest: Option<u16>,
    /// The mission that is shown, and whether it is marked as followed.
    shown: Option<(u16, bool)>,
    given: Option<Given>,
    /// Something that is shown is another.
    is_stale: bool,
}

impl Quests {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::Quests(all) => {
                self.all.clone_from(all);
                for marked in [&mut self.hidden, &mut self.pinned] {
                    marked.retain(|number| all.iter().any(|quest| quest.number == *number));
                }
            }
            Message::Missions { quest, all } if self.quest == Some(*quest) => self.missions.clone_from(all),
            Message::Followed { .. } | Message::FollowedChanged(_) => {
                self.tracker.hear(message, now);
                for mission in &mut self.missions {
                    if let Some(followed) = self.tracker.find(mission.number) {
                        mission.clone_from(&followed.mission);
                    }
                }
            }
            _ => return,
        }
        self.is_stale = true;
    }

    /// Reads what this character chose. Each one has its own, whatever the option of the layouts says.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read_own(PART);
        let kept = kept.as_ref();
        self.turned = TURNS.map(|(name, first)| kept.and_then(|kept| kept.get(name)?.as_bool()).unwrap_or(first));
        let turned = TURNS.iter().zip(self.turned).map(|((name, _), is_on)| (*name, Value::Bool(is_on)));
        stage.change(LAYOUT, Value::Map(turned.map(|(name, is_on)| (name.to_owned(), is_on)).collect()));
        self.hidden = numbers(kept, "hidden", MOST_MARKED);
        self.pinned = numbers(kept, "pinned", MOST_MARKED);
        self.tracker.open(kept);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        for path in [DATA, CHOICE, LAYOUT] {
            stage.change(path, Value::Nil);
        }
        self.tracker.close(stage);
        *self = Self::default();
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        let turned = TURNS.map(|(name, _)| stage.is_true(&format!("{LAYOUT}.{name}")));
        let mut is_kept = turned == self.turned;
        let [.., before_new, before_go] = self.turned;
        let [.., follows_new, lets_go] = turned;
        self.turned = turned;
        let mut orders = Vec::new();
        if let Some(mission) = taken(stage, "show") {
            let quest = self.tracker.find(mission).map_or(Value::Nil, |followed| number(followed.quest));
            stage.change(&format!("{CHOICE}.quest"), quest);
            stage.change(&format!("{CHOICE}.mission"), number(mission));
            stage.open_window(WINDOW);
        }
        for (name, marked) in [("hide", &mut self.hidden), ("pin", &mut self.pinned)] {
            if let Some(quest) = taken(stage, name) {
                turn(marked, quest);
                stage.change(&format!("{CHOICE}.quest"), number(quest));
                (is_kept, self.is_stale) = (false, true);
            }
        }
        orders.extend(self.show(stage));
        let has_turned = (before_new, before_go) != (follows_new, lets_go);
        let change = self.tracker.update(now, has_turned, stage);
        if let Some(missions) = change.asks {
            orders.push(Order::FollowMissions { missions, new: follows_new, lets_go });
        }
        if !is_kept || change.keeps {
            layouts.keep_own(PART, Some(self.kept()));
        }
        orders
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.tracker.wake_at()
    }

    fn kept(&self) -> Kind {
        let turned = TURNS.iter().zip(self.turned).map(|((name, _), is_on)| ((*name).to_owned(), Kind::Boolean(is_on)));
        let marked = [("hidden", &self.hidden), ("pinned", &self.pinned)];
        let marked = marked.map(|(name, marked)| (name.to_owned(), list(marked)));
        Kind::Table(Table::from_iter(turned.chain(marked).chain(self.tracker.kept())))
    }

    /// Fills the window of the log while it is open.
    fn show(&mut self, stage: &mut Stage) -> Vec<Order> {
        if !stage.interface.is_open(WINDOW) {
            if self.given.take().is_some() {
                stage.change(DATA, Value::Nil);
                for name in ["quest", "mission", "follows"] {
                    stage.change(&format!("{CHOICE}.{name}"), Value::Nil);
                }
                (self.all, self.missions, self.quest) = (Vec::new(), Vec::new(), None);
            }
            return Vec::new();
        }
        let mut orders = Vec::new();
        if self.given.is_none() {
            orders.push(Order::AskQuests);
            stage.change(&format!("{CHOICE}.search"), "".into());
            stage.change(&format!("{CHOICE}.order"), "name".into());
        }
        let [shows_done, shows_hidden, ..] = self.turned;
        let given = Given {
            search: stage.text(&format!("{CHOICE}.search")).to_lowercase(),
            order: stage.text(&format!("{CHOICE}.order")),
            shows_done,
            shows_hidden,
        };
        let is_new = std::mem::take(&mut self.is_stale) || self.given.as_ref() != Some(&given);
        let rows = if is_new { self.show_quests(&given, stage) } else { Vec::new() };
        self.given = Some(given);

        let chosen = chosen(stage, "quest");
        // What was asked for before the log came waits for it.
        if !self.all.is_empty() && (is_new || chosen != self.quest) {
            let is_seen = |quest: &u16| if is_new { rows.contains(quest) } else { self.is_shown(*quest, stage) };
            let quest = chosen.filter(is_seen).or_else(|| rows.first().copied()).or(self.quest.filter(|_| !is_new));
            stage.change(&format!("{CHOICE}.quest"), quest.map_or(Value::Nil, number));
            if quest != self.quest {
                self.quest = quest;
                self.missions.clear();
                orders.extend(quest.map(Order::AskMissions));
                self.show_missions(stage);
            } else if is_new {
                self.show_missions(stage);
            }
        }
        self.show_mission(stage);
        orders
    }

    fn is_shown(&self, quest: u16, stage: &Stage) -> bool {
        let Value::List(rows) = stage.value(&format!("{DATA}.rows")) else { return false };
        rows.iter().any(|row| row.get("number") == Some(&number(quest)))
    }

    /// Returns the quests that are seen, in order.
    fn show_quests(&self, given: &Given, stage: &mut Stage) -> Vec<u16> {
        let is_hidden = |quest: &Quest| self.hidden.contains(&quest.number);
        let is_pinned = |quest: &Quest| self.pinned.contains(&quest.number);
        let mut rows: Vec<&Quest> = self.all.iter().collect();
        rows.retain(|quest| {
            (given.shows_done || !quest.is_done)
                && (given.shows_hidden || !is_hidden(quest))
                && quest.name.to_lowercase().contains(&given.search)
        });
        rows.sort_by(|one, other| {
            let by_name = || one.name.cmp(&other.name);
            is_pinned(other).cmp(&is_pinned(one)).then_with(|| match given.order.as_str() {
                "name-backwards" => by_name().reverse(),
                "done-first" => other.is_done.cmp(&one.is_done).then_with(by_name),
                "done-last" => one.is_done.cmp(&other.is_done).then_with(by_name),
                _ => by_name(),
            })
        });
        let row = |quest: &&Quest| {
            Value::map([
                ("number", number(quest.number)),
                ("name", quest.name.as_str().into()),
                ("is-done", quest.is_done.into()),
                ("is-hidden", is_hidden(quest).into()),
                ("is-pinned", is_pinned(quest).into()),
            ])
        };
        let count = |is: &dyn Fn(&Quest) -> bool| (self.all.iter().filter(|quest| is(quest)).count() as u32).into();
        stage.change(&format!("{DATA}.rows"), Value::List(rows.iter().map(row).collect()));
        stage.change(&format!("{DATA}.orders"), Value::List(ORDERS.into_iter().map(Value::from).collect()));
        stage.change(&format!("{DATA}.done"), count(&|quest| quest.is_done));
        stage.change(&format!("{DATA}.hidden"), count(&is_hidden));
        rows.iter().map(|quest| quest.number).collect()
    }

    fn show_missions(&mut self, stage: &mut Stage) {
        self.missions.sort_by(|one, other| match one.name.cmp(&other.name) {
            Ordering::Equal => one.number.cmp(&other.number),
            order => order,
        });
        let row = |mission: &Mission| {
            Value::map([
                ("number", number(mission.number)),
                ("name", mission.name.as_str().into()),
                ("is-done", mission.is_done.into()),
                ("text", mission.text.as_str().into()),
            ])
        };
        let name = self.all.iter().find(|quest| Some(quest.number) == self.quest).map(|quest| quest.name.as_str());
        stage.change(&format!("{DATA}.name"), name.map_or(Value::Nil, Value::from));
        stage.change(&format!("{DATA}.missions"), Value::List(self.missions.iter().map(row).collect()));
    }

    /// The text of the mission that is chosen, and whether it is followed.
    fn show_mission(&mut self, stage: &mut Stage) {
        // The one that was asked for waits until the server tells about its quest.
        if self.missions.is_empty() {
            stage.change(&format!("{DATA}.mission"), Value::Nil);
            self.shown = None;
            return;
        }
        let chosen = chosen(stage, "mission");
        let mission = self.missions.iter().find(|mission| Some(mission.number) == chosen).or(self.missions.first());
        let Some(mission) = mission else { return };
        let is_followed = self.tracker.follows(mission.number);
        let follows = format!("{CHOICE}.follows");
        if self.shown == Some((mission.number, is_followed)) && stage.is_true(&follows) != is_followed {
            stage.change(&format!("{CHOICE}.follow"), number(mission.number));
        }
        // It is only marked after the server agrees.
        stage.change(&follows, is_followed.into());
        self.shown = Some((mission.number, is_followed));
        let shown = Value::map([
            ("number", number(mission.number)),
            ("text", mission.text.as_str().into()),
            ("is-full", (!is_followed && !self.tracker.has_room()).into()),
        ]);
        let path = format!("{DATA}.mission");
        if stage.value(&path) != shown {
            stage.change(&path, shown);
        }
        if chosen != Some(mission.number) {
            stage.change(&format!("{CHOICE}.mission"), number(mission.number));
        }
    }
}

/// Takes what a window asked for, so that it is done only once.
fn taken(stage: &mut Stage, name: &str) -> Option<u16> {
    let asked = chosen(stage, name)?;
    stage.change(&format!("{CHOICE}.{name}"), Value::Nil);
    Some(asked)
}

fn chosen(stage: &Stage, name: &str) -> Option<u16> {
    stage.number(&format!("{CHOICE}.{name}")).map(|number| number as u16)
}

fn number(number: u16) -> Value {
    u32::from(number).into()
}

fn turn(marked: &mut Vec<u16>, number: u16) {
    if marked.contains(&number) {
        marked.retain(|own| *own != number);
    } else {
        marked.push(number);
    }
}

fn numbers(kept: Option<&Kind>, name: &str, most: usize) -> Vec<u16> {
    let list = kept.and_then(|kept| kept.get(name)?.as_array()).into_iter().flatten();
    list.filter_map(|number| number.as_integer()?.try_into().ok()).take(most).collect()
}

fn list(numbers: &[u16]) -> Kind {
    Kind::Array(numbers.iter().map(|number| Kind::Integer((*number).into())).collect())
}

#[cfg(test)]
mod tests;
