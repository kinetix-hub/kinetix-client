// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is seen for a moment on the map: effects, what flies from one tile to another, and the numbers of who loses or
//! gains life. The times are the ones of the official client.

mod amounts;

use std::collections::VecDeque;

use kinetix_assets::Appearances;
use kinetix_core::{EffectSource, Position, light_color};
use kinetix_protocol::{Effect, Message, Trail};

pub use amounts::Amounts;

use crate::options::Seen;

/// Pixels of a tile.
const TILE: f32 = 32.0;
/// More than what fits on the screen. The oldest go first.
const MOST_EFFECTS: usize = 1024;
const MOST_MISSILES: usize = 256;
const MOST_AMOUNTS: usize = 256;
/// Tiles from the player where they are kept when it goes to another place.
const FAR: u16 = 20;
/// Less than this is as nothing.
const LEAST_SEEN: f32 = 0.01;
/// Milliseconds that something takes to fly over a tile. What is longer than whole tiles is as fast as them.
pub const FLIES: u64 = 150;
/// Milliseconds that a number is seen.
const RISES: u64 = 1000;
/// Two of the same color that come within this time are one.
const JOINS: u64 = 100;
/// From the corner of the tile to the number, in pixels of the world.
const NUMBER: (f32, f32) = (16.0, 8.0);

struct Shown {
    at: Position,
    effect: u16,
    begins: u64,
    /// `None` for the ones that only the server ends.
    ends: Option<u64>,
    opacity: f32,
}

struct Flying {
    missile: u16,
    side: (u8, u8),
    floor: u8,
    from: (f32, f32),
    to: (f32, f32),
    begins: u64,
    takes: u64,
    opacity: f32,
}

struct Rising {
    at: Position,
    amount: u64,
    color: u8,
    begins: u64,
    /// Pixels that who is there is raised.
    raised: f32,
}

/// An effect on a tile, at this moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passing {
    pub effect: u16,
    /// Milliseconds since it began. `None` when it still waits.
    pub age: Option<u64>,
    pub opacity: f32,
}

/// Something that flies, at this moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Missile {
    pub missile: u16,
    /// To which side, from the picture of the northwest: across and down.
    pub side: (u8, u8),
    pub floor: u8,
    /// Its corner, in pixels of the world.
    pub at: (f32, f32),
    pub opacity: f32,
}

/// A number, at this moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Number {
    pub at: Position,
    /// Pixels of the world from the corner of the tile.
    pub place: (f32, f32),
    pub amount: u64,
    pub color: [u8; 3],
    /// How much of its time is over, from zero to one.
    pub part: f32,
}

#[derive(Default)]
pub struct Effects {
    pub wanted: Seen,
    shown: VecDeque<Shown>,
    flying: VecDeque<Flying>,
    rising: VecDeque<Rising>,
    now: u64,
    /// What there is at this moment, by its tile. The ones of a tile keep their order.
    here: Vec<(Position, Passing)>,
    missiles: Vec<Missile>,
}

impl Effects {
    /// `raised` tells how many pixels what is on a tile is raised.
    pub fn hear(&mut self, message: &Message, now: u64, files: &Appearances, raised: impl Fn(Position) -> i32) {
        match message {
            Message::Effects(effects) => {
                for effect in effects {
                    match *effect {
                        Effect::Shown { at, effect, wait, source } => {
                            let opacity = self.wanted.opacity(source);
                            let Some(look) = files.effect(effect).filter(|_| opacity >= LEAST_SEEN) else { continue };
                            let begins = now + u64::from(wait);
                            let ends = files.lasts(look).map(|lasts| begins + lasts);
                            push(&mut self.shown, MOST_EFFECTS, Shown { at, effect, begins, ends, opacity });
                        }
                        Effect::Flies(trail) => self.fly(trail, now, files, &raised),
                        Effect::Sound { .. } => {}
                    }
                }
            }
            Message::EffectEnded { at, effect } => {
                self.shown.retain(|shown| (shown.at, shown.effect) != (*at, *effect));
            }
            Message::Amount { at, amounts, .. } if self.wanted.amounts => {
                for &(amount, color) in amounts {
                    self.rise(*at, amount, color, now, &raised);
                }
            }
            // Another floor or a far place.
            Message::Map { center, .. } => {
                let is_near = |at: Position| at.x.abs_diff(center.x) < FAR && at.y.abs_diff(center.y) < FAR;
                self.shown.retain(|shown| is_near(shown.at));
                self.rising.retain(|rising| is_near(rising.at));
            }
            _ => {}
        }
    }

    fn fly(&mut self, trail: Trail, now: u64, files: &Appearances, raised: &impl Fn(Position) -> i32) {
        let Trail { from, to, missile, source } = trail;
        let opacity = self.wanted.opacity(source);
        if opacity < LEAST_SEEN || files.missile(missile).is_none() {
            return;
        }
        let across = f32::from(to.x) - f32::from(from.x);
        let down = f32::from(to.y) - f32::from(from.y);
        let takes = across.hypot(down) as u64 * FLIES;
        if takes == 0 {
            return;
        }
        let corner = |at: Position| {
            let raised = raised(at) as f32;
            (f32::from(at.x) * TILE - raised, f32::from(at.y) * TILE - raised)
        };
        let flying = Flying {
            missile,
            side: side(across, down),
            floor: from.z,
            from: corner(from),
            to: corner(to),
            begins: now,
            takes,
            opacity,
        };
        push(&mut self.flying, MOST_MISSILES, flying);
    }

    fn rise(&mut self, at: Position, amount: u64, color: u8, now: u64, raised: &impl Fn(Position) -> i32) {
        if amount == 0 {
            return;
        }
        let same = |rising: &&mut Rising| rising.at == at && rising.color == color && now < rising.begins + JOINS;
        if let Some(rising) = self.rising.iter_mut().rev().find(same) {
            rising.amount = rising.amount.saturating_add(amount);
            return;
        }
        let raised = raised(at) as f32;
        push(&mut self.rising, MOST_AMOUNTS, Rising { at, amount, color, begins: now, raised });
    }

    /// Finds what there is at a moment, for a frame.
    pub fn settle(&mut self, now: u64) {
        self.now = now;
        self.shown.retain(|shown| shown.ends.is_none_or(|ends| now < ends));
        self.flying.retain(|flying| now < flying.begins + flying.takes);
        self.rising.retain(|rising| now < rising.begins + RISES);
        self.here.clear();
        self.here.extend(self.shown.iter().map(|shown| {
            let passing = Passing { effect: shown.effect, age: now.checked_sub(shown.begins), opacity: shown.opacity };
            (shown.at, passing)
        }));
        self.here.sort_by_key(|(at, _)| *at);
        self.missiles.clear();
        self.missiles.extend(self.flying.iter().map(|flying| {
            let part = now.saturating_sub(flying.begins) as f32 / flying.takes as f32;
            let between = |from: f32, to: f32| from + ((to - from) * part + 0.5).floor();
            Missile {
                missile: flying.missile,
                side: flying.side,
                floor: flying.floor,
                at: (between(flying.from.0, flying.to.0), between(flying.from.1, flying.to.1)),
                opacity: flying.opacity,
            }
        }));
    }

    pub fn at(&self, tile: Position) -> impl Iterator<Item = Passing> {
        let first = self.here.partition_point(|(at, _)| *at < tile);
        self.here.iter().skip(first).take_while(move |(at, _)| *at == tile).map(|(_, passing)| *passing)
    }

    pub fn missiles(&self) -> &[Missile] {
        &self.missiles
    }

    /// The numbers, from the oldest.
    pub fn numbers(&self) -> impl Iterator<Item = Number> {
        self.rising.iter().map(|rising| Number {
            at: rising.at,
            place: (NUMBER.0 - rising.raised, NUMBER.1 - rising.raised),
            amount: rising.amount,
            color: light_color(rising.color),
            part: (self.now.saturating_sub(rising.begins) as f32 / RISES as f32).min(1.0),
        })
    }

    /// In how many milliseconds something moves or begins. The effects that are seen change with their pictures.
    pub fn next_change(&self) -> Option<u32> {
        if !self.flying.is_empty() || !self.rising.is_empty() {
            return Some(0);
        }
        let waiting = self.shown.iter().filter_map(|shown| shown.begins.checked_sub(self.now));
        waiting.filter(|&left| left > 0).min().and_then(|left| u32::try_from(left).ok())
    }
}

/// How much is seen of what each one makes.
impl Seen {
    fn opacity(&self, source: EffectSource) -> f32 {
        match source {
            EffectSource::World => 1.0,
            EffectSource::Own => self.own,
            EffectSource::OtherPlayer => self.others,
            EffectSource::Creature => self.creatures,
            EffectSource::Boss => self.bosses,
        }
    }
}

fn push<T>(list: &mut VecDeque<T>, most: usize, one: T) {
    if list.len() >= most {
        list.pop_front();
    }
    list.push_back(one);
}

/// Which of the nine pictures goes that way: the ones of the sides are for less than an eighth of a turn around each.
pub fn side(across: f32, down: f32) -> (u8, u8) {
    let angle = (-down).atan2(across).to_degrees();
    match angle {
        _ if angle.abs() >= 157.5 => (0, 1),
        112.5.. => (0, 0),
        67.5.. => (1, 0),
        22.5.. => (2, 0),
        -22.5.. => (2, 1),
        -67.5.. => (2, 2),
        -112.5.. => (1, 2),
        _ => (0, 2),
    }
}

#[cfg(test)]
mod tests;
