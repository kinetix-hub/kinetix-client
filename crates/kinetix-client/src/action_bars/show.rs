// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Puts the bars in the data of the windows: only what is seen, and only what changed.

use std::time::Instant;

use kinetix_ui::Value;

use super::board::{BUTTONS, Button, Side, Slot};
use super::{ActionBars, CARRIED, DATA, Reach, WAITING, view};
use crate::stage::{Stage, Taken};

/// Sizes of the official client, in interface pixels.
const BUTTON: f32 = 34.0;
const GAP: f32 = 2.0;
/// The two small buttons at each end of a bar.
const ENDS: f32 = 2.0 * (17.0 + GAP);
const LOCK_WIDTH: f32 = 12.0;
const LOCK_HEIGHT: f32 = 16.0;
/// The bar with the waits, with what is around it.
const WAITS: f32 = GAP + 24.0;
/// Between the bars at the sides and the map: a line and a gap.
const EDGE: f32 = 3.0;

/// A bar as it is on the screen.
pub struct SeenBar {
    pub number: u8,
    /// How many buttons before the ones that are seen.
    pub first: u8,
    buttons: Vec<Value>,
}

impl SeenBar {
    /// The buttons that are seen.
    pub fn slots(&self) -> impl Iterator<Item = Slot> {
        (1..=self.buttons.len() as u8).map(|button| Slot::new(self.number, self.first + button))
    }

    /// The most that can be before.
    pub fn last(&self) -> u8 {
        BUTTONS.saturating_sub(self.buttons.len() as u8)
    }
}

#[derive(Default)]
pub struct Seen {
    pub bars: Vec<SeenBar>,
    is_locked: bool,
}

/// How long bars beside each other are, across.
fn across(bars: usize) -> f32 {
    if bars == 0 { 0.0 } else { bars as f32 * (BUTTON + GAP) - GAP }
}

/// How many buttons fit in a bar.
fn fitting(length: f32) -> usize {
    (((length - ENDS + GAP) / (BUTTON + GAP)).floor().max(0.0) as usize).min(BUTTONS.into())
}

fn place_of(side: Side, bar: usize, button: usize) -> String {
    format!("{DATA}.{}.bars.{bar}.buttons.{button}", side.name())
}

impl ActionBars {
    /// The room that the map and the chat lose.
    pub(super) fn taken(&self) -> Taken {
        let sides = [Side::Left, Side::Right].map(|side| match self.board.bars(side).len() {
            0 => 0.0,
            bars => across(bars) + EDGE,
        });
        let waits = if self.has_waiting_bar { WAITS } else { 0.0 };
        let bars = match self.board.bars(Side::Bottom).len() {
            0 => 0.0,
            bars => GAP + across(bars),
        };
        // The same room stays under them, and alone when there is none.
        Taken { left: sides[0], right: sides[1], below: bars + waits + GAP }
    }

    pub(super) fn forget_seen(&mut self, stage: &mut Stage) {
        stage.change(DATA, Value::Nil);
        stage.change(WAITING, Value::Nil);
        self.seen.clear();
        self.waited.clear();
        self.waiting = Default::default();
        self.is_stale = true;
    }

    /// Which button is at this part of the data.
    pub(super) fn slot_at(&self, path: &str) -> Option<Slot> {
        let (side, rest) = path.strip_prefix(DATA)?.strip_prefix('.')?.split_once(".bars.")?;
        let side = Side::ALL.into_iter().find(|known| known.name() == side)?;
        let (bar, rest) = rest.split_once(".buttons.")?;
        let bar = self.seen.get(&side)?.bars.get(bar.parse::<usize>().ok()?)?;
        let (button, part) = match rest.split_once(".popup.0.parts.") {
            Some((button, part)) => (button, Some(view::parts(side).nth(part.parse().ok()?)?)),
            None => (rest, None),
        };
        let button = button.parse::<u8>().ok().filter(|&button| usize::from(button) < bar.buttons.len())?;
        Some(Slot { bar: bar.number, button: bar.first + button + 1, part })
    }

    /// How many buttons fit in the bars of a side.
    fn room(side: Side, stage: &Stage) -> usize {
        let scale = stage.interface.letters().1;
        fitting(match side {
            Side::Bottom => stage.interface.area("#game").map_or(0.0, |area| area.width / scale) - LOCK_WIDTH - GAP,
            _ => {
                let height = stage.interface.area("#map").map_or(0.0, |area| area.height / scale);
                height - LOCK_HEIGHT - Self::top(side, stage)
            }
        })
    }

    /// How far down the bars at a side begin: below the buttons that open the panels, when these are over them.
    fn top(side: Side, stage: &Stage) -> f32 {
        let name = if side == Side::Left { "#sidebars .left" } else { "#sidebars .right" };
        let (Some(map), Some(buttons)) = (stage.interface.area("#map"), stage.interface.area(name)) else { return 0.0 };
        let is_over = buttons.x < map.x + map.width && map.x < buttons.x + buttons.width;
        let down = (buttons.y + buttons.height - map.y) / stage.interface.letters().1;
        if side != Side::Bottom && is_over { down.max(0.0).round() } else { 0.0 }
    }

    pub(super) fn show(&mut self, now: Instant, reach: &Reach<'_>, stage: &mut Stage) {
        for side in Side::ALL {
            let count = Self::room(side, stage);
            let is_same =
                self.seen.get(&side).is_some_and(|seen| seen.bars.iter().all(|bar| bar.buttons.len() == count));
            if self.is_stale || !is_same {
                self.show_side(side, count, reach, stage);
            }
            let (path, top) = (format!("{DATA}.{}.top", side.name()), f64::from(Self::top(side, stage)));
            if stage.number(&path) != Some(top) {
                stage.change(&path, top.into());
            }
        }
        if self.is_stale {
            stage.taken = self.taken();
        }
        if self.is_stale || self.next_tick.is_some_and(|tick| tick <= now) {
            self.show_waits(reach, stage);
            let is_seen = self.has_waiting_bar || self.wanted.wait || self.wanted.seconds;
            self.next_tick = self.waits.pace().filter(|_| is_seen).map(|pace| now + pace);
        }
        self.is_stale = false;
    }

    fn show_side(&mut self, side: Side, count: usize, reach: &Reach<'_>, stage: &mut Stage) {
        let scene = self.scene(reach, stage);
        let bars = self.board.bars(side).into_iter().map(|number| {
            let first = self.board.first.get(&number).copied().unwrap_or(0).min(BUTTONS.saturating_sub(count as u8));
            let slots = (0..count as u8).map(|button| Slot::new(number, first + button + 1));
            let buttons = slots.map(|slot| scene.face(slot, self.opened == Some(slot))).collect();
            SeenBar { number, first, buttons }
        });
        let new = Seen { bars: bars.collect(), is_locked: self.board.locked.contains(&side) };
        let old = self.seen.get(&side);
        let shape = |seen: &Seen| {
            let bars = seen.bars.iter().map(|bar| (bar.number, bar.first, bar.buttons.len()));
            (seen.is_locked, bars.collect::<Vec<_>>())
        };
        let path = format!("{DATA}.{}", side.name());
        if old.is_none_or(|old| shape(old) != shape(&new)) {
            let bars = new.bars.iter().map(|bar| {
                Value::map([
                    ("first", u32::from(bar.first).into()),
                    ("last", u32::from(bar.last()).into()),
                    ("buttons", Value::List(bar.buttons.clone())),
                ])
            });
            let side = Value::map([("locked", new.is_locked.into()), ("bars", Value::List(bars.collect()))]);
            stage.change(&path, side);
            self.waited.retain(|own, _| !own.starts_with(&path));
        } else if let Some(old) = old {
            for (place, (old, new)) in old.bars.iter().zip(&new.bars).enumerate() {
                for (button, (old, new)) in old.buttons.iter().zip(&new.buttons).enumerate() {
                    if old != new {
                        let path = place_of(side, place, button);
                        stage.change(&path, new.clone());
                        self.waited.retain(|own, _| *own != path && !own.starts_with(&format!("{path}.")));
                    }
                }
            }
        }
        self.seen.insert(side, new);
    }

    /// The time that each button and each spell has left.
    fn show_waits(&mut self, reach: &Reach<'_>, stage: &mut Stage) {
        let scene = self.scene(reach, stage);
        let mut waited = std::collections::BTreeMap::new();
        for (side, seen) in self.seen.iter().filter(|_| !self.waits.is_empty()) {
            for (place, bar) in seen.bars.iter().enumerate() {
                for button in 0..bar.buttons.len() {
                    let slot = Slot::new(bar.number, bar.first + button as u8 + 1);
                    let Some(own) = self.board.button(slot) else { continue };
                    let path = place_of(*side, place, button);
                    let mut look = |path: String, slot| {
                        let wait = scene.current(slot).and_then(|action| scene.wait(action));
                        if let Some(wait) = wait {
                            waited.insert(path, (wait.percent(scene.now), wait.text(scene.now)));
                        }
                    };
                    if self.opened == Some(slot) && matches!(own, Button::Many(_)) {
                        for (place, part) in view::parts(*side).enumerate() {
                            look(format!("{path}.popup.0.parts.{place}"), Slot { part: Some(part), ..slot });
                        }
                    }
                    look(path, slot);
                }
            }
        }
        let waiting = scene.waiting();
        let wanted = self.wanted;
        for path in self.waited.keys().filter(|path| !waited.contains_key(*path)) {
            stage.change(&format!("{path}.wait"), Value::Nil);
            stage.change(&format!("{path}.left"), Value::Nil);
        }
        for (path, (percent, left)) in &waited {
            let old = self.waited.get(path);
            if old.is_none_or(|(old, _)| old != percent) {
                stage.change(&format!("{path}.wait"), if wanted.wait { (*percent).into() } else { Value::Nil });
            }
            if old.is_none_or(|(_, old)| old != left) {
                // As the official client, which hides the last moment.
                let left = if left == "0.0" || !wanted.seconds { Value::Nil } else { left.as_str().into() };
                stage.change(&format!("{path}.left"), left);
            }
        }
        self.waited = waited;
        for ((name, old), new) in ["groups", "spells"].into_iter().zip(&self.waiting).zip(&waiting) {
            let is_same = old.len() == new.len() && old.iter().zip(new).all(|(old, new)| old.is_same(new));
            if !is_same || old.is_empty() {
                stage.change(&format!("{WAITING}.{name}"), Value::List(new.iter().map(view::Waiting::value).collect()));
                continue;
            }
            for (place, (_, new)) in old.iter().zip(new).enumerate().filter(|(_, (old, new))| old != new) {
                let percent = new.percent.map_or(Value::Nil, Value::from);
                stage.change(&format!("{WAITING}.{name}.{place}.percent"), percent);
            }
        }
        self.waiting = waiting;
    }

    /// Takes along what a button does.
    pub(super) fn show_carried_slot(&self, slot: Slot, stage: &mut Stage) {
        let Some((side, place, button)) = self.seen.iter().find_map(|(side, seen)| {
            let (place, bar) = seen.bars.iter().enumerate().find(|(_, bar)| bar.number == slot.bar)?;
            let button = slot.button.checked_sub(bar.first + 1)?;
            (usize::from(button) < bar.buttons.len()).then_some((*side, place, usize::from(button)))
        }) else {
            return;
        };
        let path = place_of(side, place, button);
        let part = slot.part.and_then(|part| view::parts(side).position(|own| own == part));
        let action = stage.value(&part.map_or(path.clone(), |part| format!("{path}.popup.0.parts.{part}")));
        self.show_carried(action, stage);
    }

    /// The action that is carried goes with the pointer.
    pub(super) fn show_carried(&self, action: Value, stage: &mut Stage) {
        let scale = stage.interface.letters().1;
        let at = |place: f32| f64::from((place / scale - BUTTON / 2.0).round());
        let (x, y) = (at(self.pointer.x), at(self.pointer.y));
        // The place alone changes many times.
        if stage.is_true(CARRIED) {
            stage.change(&format!("{CARRIED}.0.x"), x.into());
            stage.change(&format!("{CARRIED}.0.y"), y.into());
        } else {
            let carried = Value::map([("action", action), ("x", x.into()), ("y", y.into())]);
            stage.change(CARRIED, Value::List(vec![carried]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_buttons_fit_and_never_more_than_there_are() {
        assert_eq!(fitting(ENDS + 34.0), 1);
        assert_eq!(fitting(ENDS + 34.0 + 35.0), 1);
        assert_eq!(fitting(ENDS + 34.0 + 36.0), 2);
        assert_eq!((fitting(-50.0), fitting(20_000.0)), (0, 50));
        assert_eq!((across(0), across(1), across(3)), (0.0, 34.0, 106.0));
    }
}
