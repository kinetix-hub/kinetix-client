// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::VecDeque;

use kinetix_core::Way;
use kinetix_protocol::Order;

/// Presses kept while a step is going on. More would keep the character walking after the player stopped.
const MOST_PRESSES: usize = 2;
/// A press that could not become a step in this time is forgotten.
const PRESS_LIFE: u64 = 500;
/// A key against a wall asks again only after this time.
const AFTER_REFUSAL: u64 = 200;
/// The server did not answer about a step. Something else must have happened to it.
const NO_ANSWER: u64 = 1_000;
/// How long a key is down before it is more than a press, until the player says another.
const HOLD: u64 = 250;
/// How long the server may take to look at an order.
const SERVER_BEAT: u64 = 50;
/// How long an order takes to go and its result to come, until it is measured.
const FIRST_DELAY: u64 = 60;
const MOST_DELAY: u64 = 500;

struct Asked {
    way: Way,
    at: u64,
    /// By a key that stays down, and not by its press.
    held: bool,
    /// Nothing was going on, so the answer tells the delay.
    from_rest: bool,
}

/// Turns the keys that are down into one step after the other.
///
/// The server keeps one step waiting while another goes on. The next one is asked for a little before the current one
/// ends, so that the character does not stop between them. Nothing is guessed: it only moves when the server says so.
pub(crate) struct Legs {
    /// Keys that are down, the last one first, and since when.
    held: Vec<(Way, u64)>,
    /// How long a key is down before it walks again.
    // ASSUMED(15.40): the official client only says that a higher one helps who has very fast characters.
    pub hold: u64,
    presses: VecDeque<(Way, u64)>,
    asked: Option<Asked>,
    /// When a step that did not begin was given up, until the server answers.
    gave_up: Option<u64>,
    /// When the current step ends.
    ends: u64,
    /// Something was in the way, and nothing is asked until then.
    not_before: u64,
    delay: Option<u64>,
}

impl Default for Legs {
    fn default() -> Self {
        Self {
            held: Vec::new(),
            hold: HOLD,
            presses: VecDeque::new(),
            asked: None,
            gave_up: None,
            ends: 0,
            not_before: 0,
            delay: None,
        }
    }
}

impl Legs {
    pub fn press(&mut self, way: Way, now: u64) {
        self.release(way);
        self.held.insert(0, (way, now));
        self.presses.truncate(MOST_PRESSES - 1);
        self.presses.push_back((way, now));
    }

    pub fn release(&mut self, way: Way) {
        self.held.retain(|(held, _)| *held != way);
    }

    pub fn release_all(&mut self) {
        self.held.clear();
        self.presses.clear();
    }

    /// The server moved the character, and the step takes this time.
    pub fn stepped(&mut self, way: Option<Way>, now: u64, takes: u64) {
        if let Some(asked) = self.asked.take_if(|asked| way.is_none_or(|way| way == asked.way))
            && asked.from_rest
        {
            let delay = now.saturating_sub(asked.at);
            // Goes up at once and down slowly: asking too late stops the character, too early only a little less.
            self.delay = Some(self.delay.map_or(delay, |before| delay.max((before * 7 + delay) / 8)).min(MOST_DELAY));
        }
        self.ends = now + takes;
    }

    pub fn refused(&mut self, now: u64) {
        if self.gave_up.take().is_some_and(|at| now < at + NO_ANSWER) {
            return;
        }
        self.asked = None;
        self.not_before = now + AFTER_REFUSAL;
    }

    /// What to ask the server for now, if anything.
    pub fn next(&mut self, now: u64) -> Option<Order> {
        while self.presses.front().is_some_and(|(_, at)| now > at + PRESS_LIFE.max(self.ends.saturating_sub(*at))) {
            self.presses.pop_front();
        }
        self.asked.take_if(|asked| now >= asked.at + NO_ANSWER);
        let press = self.presses.front().map(|(way, _)| *way);
        let first = self.held.first().copied();
        // With a step going on for another key, this one is still the one that the player wants.
        let wanted = press.or(first.map(|(way, _)| way));
        if let Some(asked) = &self.asked {
            // Only a step nobody pressed for is given up, or a short press would do nothing.
            if asked.held && wanted.is_none() {
                self.asked = None;
                self.gave_up = Some(now);
                return Some(Order::StopWalking);
            }
            if !asked.held || wanted == Some(asked.way) {
                return None;
            }
        }
        let way = wanted?;
        if now < self.next_at() || (press.is_none() && now < self.repeats_at()) {
            return None;
        }
        self.presses.pop_front();
        self.asked = Some(Asked { way, at: now, held: press.is_none(), from_rest: now >= self.ends });
        Some(Order::Step(way))
    }

    /// When there may be something to ask for even if nothing else happens.
    pub fn wake_at(&self) -> Option<u64> {
        let wants = !self.held.is_empty() || !self.presses.is_empty();
        match &self.asked {
            Some(asked) => wants.then_some(asked.at + NO_ANSWER),
            None if self.presses.is_empty() => wants.then(|| self.next_at().max(self.repeats_at())),
            None => wants.then(|| self.next_at()),
        }
    }

    pub fn is_busy(&self) -> bool {
        self.asked.is_some() || !self.held.is_empty() || !self.presses.is_empty()
    }

    fn repeats_at(&self) -> u64 {
        self.held.first().map_or(0, |(_, since)| since + self.hold)
    }

    fn next_at(&self) -> u64 {
        self.ends.saturating_sub(self.delay.unwrap_or(FIRST_DELAY) + SERVER_BEAT).max(self.not_before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAST: Option<Order> = Some(Order::Step(Way::East));
    const NORTH: Option<Order> = Some(Order::Step(Way::North));

    #[test]
    fn a_short_press_is_one_step() {
        let mut legs = Legs::default();
        legs.press(Way::East, 1_000);
        legs.release(Way::East);
        assert_eq!(legs.next(1_000), EAST);
        assert_eq!(legs.next(1_001), None);
        legs.stepped(Some(Way::East), 1_040, 300);
        assert!((1_040..3_000).all(|now| legs.next(now).is_none()));
        assert!(!legs.is_busy() && legs.wake_at().is_none());
    }

    #[test]
    fn a_key_that_stays_down_asks_before_the_step_ends() {
        let mut legs = Legs::default();
        legs.press(Way::East, 1_000);
        assert_eq!(legs.next(1_000), EAST);
        legs.stepped(Some(Way::East), 1_040, 300);
        // The answer took 40 ms and the server may take 50.
        assert_eq!(legs.wake_at(), Some(1_250));
        assert_eq!((legs.next(1_249), legs.next(1_250), legs.next(1_251)), (None, EAST, None));
        // Released before that step begins, it does not happen.
        legs.release(Way::East);
        assert_eq!((legs.next(1_300), legs.next(1_301)), (Some(Order::StopWalking), None));
        // The answer to that is not a wall.
        legs.refused(1_340);
        legs.press(Way::North, 1_345);
        assert_eq!(legs.next(1_345), NORTH);
    }

    #[test]
    fn a_key_only_walks_again_after_it_is_held() {
        let mut legs = Legs { hold: 600, ..Legs::default() };
        legs.press(Way::East, 1_000);
        assert_eq!(legs.next(1_000), EAST);
        legs.stepped(Some(Way::East), 1_040, 100);
        assert_eq!(legs.wake_at(), Some(1_600));
        assert_eq!((legs.next(1_599), legs.next(1_600)), (None, EAST));
        // From then on, one after the other.
        legs.stepped(Some(Way::East), 1_640, 100);
        assert_eq!((legs.next(1_649), legs.next(1_650)), (None, EAST));
    }

    #[test]
    fn the_last_key_wins_and_takes_the_place_of_a_step_that_waits() {
        let mut legs = Legs::default();
        legs.press(Way::East, 0);
        assert_eq!(legs.next(0), EAST);
        legs.stepped(Some(Way::East), 40, 300);
        assert_eq!(legs.next(300), EAST);
        legs.press(Way::North, 310);
        assert_eq!(legs.next(310), NORTH);
        legs.stepped(Some(Way::North), 345, 300);
        legs.release(Way::North);
        assert_eq!(legs.next(600), EAST);
    }

    #[test]
    fn a_wall_and_a_silent_server_do_not_become_a_flood() {
        let mut legs = Legs::default();
        legs.press(Way::East, 0);
        let mut asked = 0;
        for now in 0..10_000 {
            if legs.next(now).is_some() {
                asked += 1;
                legs.refused(now + 1);
            }
        }
        assert!((40..=70).contains(&asked), "{asked} against a wall");
        let asked = (10_000..20_000).filter(|now| legs.next(*now).is_some()).count();
        assert!(asked <= 11, "{asked} without an answer");
    }

    #[test]
    fn presses_during_a_step_are_kept_but_not_many_nor_for_long() {
        let mut legs = Legs::default();
        legs.stepped(None, 0, 400);
        for (way, at) in [(Way::East, 10), (Way::South, 20), (Way::North, 30)] {
            legs.press(way, at);
            legs.release(way);
        }
        assert_eq!(legs.next(400), EAST);
        legs.stepped(Some(Way::East), 440, 400);
        assert_eq!(legs.next(839), NORTH);
        legs.stepped(Some(Way::North), 840, 10);
        legs.press(Way::East, 900);
        legs.release(Way::East);
        assert_eq!(legs.next(1_401), None);
    }
}
