// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The missions that stay in sight at the side. The server decides which ones; what is asked for here only shows when
//! it agrees.

use std::time::{Duration, Instant};

use kinetix_protocol::{Followed, Message};
use kinetix_ui::Value;
use toml::Value as Kind;

use super::{CHOICE, list, number, numbers, taken, turn};
use crate::stage::Stage;

const DATA: &str = "quest-tracker";
/// For so long what changed is white.
const NEWS: Duration = Duration::from_secs(5);
/// The server counts them with one byte.
const MOST: usize = 255;

struct Row {
    followed: Followed,
    changed_at: Option<Instant>,
}

#[derive(Default)]
pub struct Tracker {
    rows: Vec<Row>,
    free: u8,
    pinned: Vec<u16>,
    /// The ones in the file, until the server tells its own.
    kept: Vec<u16>,
    greets: bool,
    /// The rows are others, and the ones in the file too.
    is_stale: bool,
    keeps: bool,
}

/// What has to be done after the player, or the server, changed something.
#[derive(Default)]
pub struct Change {
    /// The missions to follow from now on.
    pub asks: Option<Vec<u16>>,
    pub keeps: bool,
}

impl Tracker {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::Followed { free, all } => {
                self.free = *free;
                let rows = all.iter().map(|followed| self.row(followed, now)).collect();
                self.rows = rows;
            }
            Message::FollowedChanged(followed) => {
                let row = self.row(followed, now);
                let number = followed.mission.number;
                let has_place = self.rows.len() < MOST;
                match self.rows.iter_mut().find(|row| row.followed.mission.number == number) {
                    Some(own) => *own = row,
                    None if has_place => self.rows.push(row),
                    None => {}
                }
            }
            _ => return,
        }
        let all: Vec<u16> = self.numbers().collect();
        self.keeps |= all != self.kept;
        (self.kept, self.is_stale) = (all, true);
    }

    /// What was in the file is not news.
    fn row(&self, followed: &Followed, now: Instant) -> Row {
        let number = followed.mission.number;
        let changed_at = match self.rows.iter().find(|row| row.followed.mission.number == number) {
            Some(before) if before.followed == *followed => before.changed_at,
            None if self.kept.contains(&number) => None,
            _ => Some(now),
        };
        Row { followed: followed.clone(), changed_at }
    }

    pub fn open(&mut self, kept: Option<&Kind>) {
        self.kept = numbers(kept, "followed", MOST);
        self.pinned = numbers(kept, "followed-pinned", MOST);
        (self.greets, self.is_stale) = (true, true);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    pub fn find(&self, mission: u16) -> Option<&Followed> {
        self.rows.iter().map(|row| &row.followed).find(|followed| followed.mission.number == mission)
    }

    pub fn follows(&self, mission: u16) -> bool {
        self.find(mission).is_some()
    }

    pub fn has_room(&self) -> bool {
        self.free > 0 || self.rows.is_empty()
    }

    pub fn kept(&self) -> [(String, Kind); 2] {
        [("followed".to_owned(), list(&self.kept)), ("followed-pinned".to_owned(), list(&self.pinned))]
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.rows.iter().filter_map(|row| Some(row.changed_at? + NEWS)).min()
    }

    fn numbers(&self) -> impl Iterator<Item = u16> {
        self.rows.iter().map(|row| row.followed.mission.number)
    }

    pub fn update(&mut self, now: Instant, has_turned: bool, stage: &mut Stage) -> Change {
        let mut change = Change { asks: None, keeps: std::mem::take(&mut self.keeps) };
        if std::mem::take(&mut self.greets) {
            // What the server already told stays, and so does what is only in the file of this computer.
            let mut all = self.kept.clone();
            all.extend(self.numbers().filter(|number| !self.kept.contains(number)));
            change.asks = Some(all);
        }
        if let Some(mission) = taken(stage, "pin-mission") {
            turn(&mut self.pinned, mission);
            self.pinned.truncate(MOST);
            (self.is_stale, change.keeps) = (true, true);
        }
        let mut wanted: Vec<u16> = self.numbers().collect();
        let before = wanted.len();
        if let Some(mission) = taken(stage, "follow") {
            turn(&mut wanted, mission);
        }
        match stage.text(&format!("{CHOICE}.leave")).as_str() {
            "" => {}
            kind => {
                let is_done = |number: &u16| self.find(*number).is_some_and(|followed| followed.mission.is_done);
                wanted.retain(|number| kind == "done" && !is_done(number));
                stage.change(&format!("{CHOICE}.leave"), Value::Nil);
            }
        }
        if has_turned || wanted.len() != before {
            change.asks = Some(wanted);
        }
        for row in &mut self.rows {
            if row.changed_at.is_some_and(|at| at + NEWS <= now) {
                (row.changed_at, self.is_stale) = (None, true);
            }
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(stage);
        }
        change
    }

    fn show(&self, stage: &mut Stage) {
        let is_pinned = |row: &Row| self.pinned.contains(&row.followed.mission.number);
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        rows.sort_by(|one, other| {
            let names = |row: &Row| (row.followed.quest_name.clone(), row.followed.mission.name.clone());
            is_pinned(other).cmp(&is_pinned(one)).then_with(|| names(one).cmp(&names(other)))
        });
        let row = |(place, row): (usize, &&Row)| {
            let mission = &row.followed.mission;
            Value::map([
                ("number", number(mission.number)),
                ("quest", row.followed.quest_name.as_str().into()),
                ("name", mission.name.as_str().into()),
                ("text", mission.text.as_str().into()),
                ("is-done", mission.is_done.into()),
                ("is-pinned", is_pinned(row).into()),
                ("is-new", row.changed_at.is_some().into()),
                ("is-first", (place == 0).into()),
            ])
        };
        stage.change(DATA, Value::map([("rows", Value::List(rows.iter().enumerate().map(row).collect()))]));
    }
}
