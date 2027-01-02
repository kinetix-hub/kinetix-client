// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a hunt goes through, one step after the other, and how it is written while the player walks it.

use kinetix_core::{Position, Way};

use crate::areas::distance;
use crate::town::Deal;

pub const MOST_STEPS: usize = 500;
/// In letters.
pub const LONGEST_LABEL: usize = 20;
/// Of what is said.
pub const LONGEST_TEXT: usize = 100;
/// In seconds.
pub const LONGEST_WAIT: u16 = 600;

/// Tiles between two points of a straight line.
const STRAIGHT: i32 = 8;
/// A turn nearer than this to the last point is not worth another one.
const CORNER: i32 = 3;
/// Farther than the steps that can come at once. Who is farther was taken there.
const FAR: i32 = 4;
/// How long a step that was asked for explains a change of floor.
const FRESH: u64 = 2_000;
/// The server may walk to a thing before using it.
const USED: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Walk(Position),
    /// Goes exactly there and then one step more, which leads to another floor or place.
    Stairs(Position, Way),
    /// Uses what is there: a ladder, a lever or a door. Zero is whatever is on top.
    Use {
        at: Position,
        item: u16,
    },
    /// Uses something that the character carries on what is there: a rope, a shovel or a pick.
    UseWith {
        at: Position,
        item: u16,
    },
    Label(String),
    /// Goes on from the label.
    Jump(String),
    /// In seconds.
    Wait(u16),
    /// Goes on from the label, unless it is time to go to the town. What comes after it is the way there and back.
    Check(String),
    /// Goes there and talks to who has this name, or to the nearest one when there is none.
    Talk {
        at: Position,
        npc: String,
        deal: Deal,
    },
    /// Says it in the open.
    Say(String),
    /// Goes there, beside the depot, and puts the loot in the stash.
    Keep(Position),
}

impl Step {
    pub fn place(&self) -> Option<Position> {
        match self {
            Self::Walk(at)
            | Self::Stairs(at, _)
            | Self::Use { at, .. }
            | Self::UseWith { at, .. }
            | Self::Talk { at, .. }
            | Self::Keep(at) => Some(*at),
            Self::Label(_) | Self::Jump(_) | Self::Wait(_) | Self::Check(_) | Self::Say(_) => None,
        }
    }
}

/// Writes a route while the player walks it. It only looks.
#[derive(Debug, Default)]
pub struct Recorder {
    own: Option<Position>,
    /// The last point that was written, while the way goes on from it.
    last: Option<Position>,
    heading: Option<(i32, i32)>,
    /// The last step that was asked for, and until when it counts.
    asked: Option<(Way, u64)>,
    /// What was used, until the player walks on.
    used: Option<(Position, u64)>,
}

impl Recorder {
    fn walk(&mut self, to: Position, route: &mut Vec<Step>) {
        if self.last != Some(to) {
            route.push(Step::Walk(to));
            self.last = Some(to);
        }
    }

    /// The player walks with a key.
    pub fn stepped(&mut self, way: Way, now: u64) {
        (self.asked, self.used) = (Some((way, now + FRESH)), None);
    }

    /// The player sent the character along these steps. The last one is what takes it to another floor.
    pub fn sent(&mut self, steps: &[Way], now: u64) {
        let takes = FRESH * steps.len() as u64;
        (self.asked, self.used) = (steps.last().map(|way| (*way, now + takes)), None);
    }

    /// The player used a thing of the map, or something on it.
    pub fn used(&mut self, step: Step, now: u64, route: &mut Vec<Step>) {
        let (Some(own), Some(at)) = (self.own, step.place()) else { return };
        self.walk(own, route);
        route.push(step);
        self.used = Some((at, now + USED));
        // The way goes on from here, even if it is the same tile.
        (self.last, self.heading) = (None, None);
    }

    /// Where the character is now. `looks` is where to, for when nobody asked for a step.
    pub fn follow(&mut self, to: Position, looks: Way, now: u64, route: &mut Vec<Step>) {
        let Some(from) = self.own.replace(to) else { return self.walk(to, route) };
        if from == to {
            return;
        }
        if from.z != to.z || distance(from, to) > FAR {
            let is_near = |at: Position| at.z == from.z && distance(at, from) <= 1;
            let by_use = self.used.take().is_some_and(|(at, until)| now < until && is_near(at));
            if !by_use {
                // The point on the stairs themselves would be the same place twice.
                if self.last == Some(from) {
                    route.pop();
                }
                let way = self.asked.filter(|(_, until)| now < *until).map_or(looks, |(way, _)| way);
                route.push(Step::Stairs(from, way));
            }
            (self.last, self.heading) = (None, None);
            return self.walk(to, route);
        }
        let heading = (i32::from(to.x) - i32::from(from.x), i32::from(to.y) - i32::from(from.y));
        let has_turned = self.heading.replace(heading).is_some_and(|before| before != heading);
        if has_turned && self.last.is_some_and(|last| distance(last, from) >= CORNER) {
            self.walk(from, route);
        }
        if self.last.is_none_or(|last| distance(last, to) >= STRAIGHT) {
            self.walk(to, route);
        }
    }

    /// Writes where it ends.
    pub fn end(mut self, route: &mut Vec<Step>) {
        if let Some(own) = self.own {
            self.walk(own, route);
        }
    }
}
