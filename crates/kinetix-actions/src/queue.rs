// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::VecDeque;

use kinetix_core::Way;
use kinetix_protocol::Order;

use crate::legs::Legs;

/// Orders in a second for everyone together, and how many of them addons and the bot can use.
const MOST_IN_A_SECOND: usize = 25;
const MOST_BY_PROGRAMS: usize = 10;
const SECOND: u64 = 1_000;
/// Orders of each asker that wait for their turn, so that programs never take the room of the player. The oldest ones
/// stay, because later ones may count on them.
const MOST_WAITING: usize = 8;
/// Programs do not walk so soon after the player did.
const HANDS_OFF: u64 = 1_000;

/// Who wants something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    Player,
    /// An addon or the bot.
    Program,
}

/// What is wanted in the game and did not leave yet.
#[derive(Default)]
pub struct Queue {
    legs: Legs,
    waiting: VecDeque<(Asker, Order)>,
    /// When the last orders left, and whose they were.
    sent: VecDeque<(u64, Asker)>,
    /// When the player last wanted to walk.
    walked_at: Option<u64>,
}

impl Queue {
    /// How many milliseconds a key is down before it walks again.
    pub fn hold_for(&mut self, time: u64) {
        self.legs.hold = time;
    }

    /// A key to walk went down.
    pub fn press(&mut self, way: Way, now: u64) {
        self.drop_steps_of_programs();
        self.legs.press(way, now);
    }

    pub fn release(&mut self, way: Way) {
        self.legs.release(way);
    }

    /// The keys are no longer for the game.
    pub fn release_all(&mut self) {
        self.legs.release_all();
    }

    /// The server moved the character of the player: which way, if it was a step, and how long it takes.
    pub fn stepped(&mut self, way: Option<Way>, now: u64, takes: u64) {
        self.legs.stepped(way, now, takes);
    }

    /// The server did not let the character go.
    pub fn refused(&mut self, now: u64) {
        self.legs.refused(now);
    }

    /// False when it is not accepted: too much is waiting, or the player is the one who walks now.
    pub fn ask(&mut self, asker: Asker, order: Order, now: u64) -> bool {
        let walks = matches!(order, Order::Step(_) | Order::Path(_) | Order::StopWalking | Order::Turn(_));
        let is_taken = self.legs.is_busy() || self.walked_at.is_some_and(|at| now < at + HANDS_OFF);
        let waiting = self.waiting.iter().filter(|(other, _)| *other == asker).count();
        if waiting >= MOST_WAITING || (asker == Asker::Program && walks && is_taken) {
            return false;
        }
        // The player goes before every program, after what the player already asked for.
        let after = |waiting: &(Asker, Order)| asker == Asker::Player && waiting.0 == Asker::Program;
        let place = self.waiting.iter().position(after).unwrap_or(self.waiting.len());
        self.waiting.insert(place, (asker, order));
        true
    }

    /// The next order that can leave now.
    pub fn next(&mut self, now: u64) -> Option<Order> {
        while self.sent.front().is_some_and(|(at, _)| now >= at + SECOND) {
            self.sent.pop_front();
        }
        if self.sent.len() >= MOST_IN_A_SECOND {
            return None;
        }
        let is_players = |waiting: &(Asker, Order)| waiting.0 == Asker::Player;
        if !self.waiting.front().is_some_and(is_players)
            && let Some(order) = self.legs.next(now)
        {
            self.walked_at = Some(now);
            self.sent.push_back((now, Asker::Player));
            return Some(order);
        }
        let by_programs = self.sent.iter().filter(|(_, asker)| *asker == Asker::Program).count();
        let (asker, order) =
            self.waiting.pop_front_if(|(asker, _)| *asker == Asker::Player || by_programs < MOST_BY_PROGRAMS)?;
        self.sent.push_back((now, asker));
        Some(order)
    }

    /// When to call [`Self::next`] again if nothing else happens.
    pub fn wake_at(&self, now: u64) -> Option<u64> {
        let room =
            if self.sent.len() >= MOST_IN_A_SECOND { self.sent.front().map(|(at, _)| at + SECOND) } else { None };
        let programs = self.waiting.front().and_then(|_| {
            self.sent.iter().find(|(_, asker)| *asker == Asker::Program).map(|(at, _)| at + SECOND).or(Some(now))
        });
        let wanted = self.legs.wake_at().into_iter().chain(programs).min()?;
        Some(room.map_or(wanted, |room| wanted.max(room)))
    }

    fn drop_steps_of_programs(&mut self) {
        self.waiting
            .retain(|(asker, order)| *asker == Asker::Player || !matches!(order, Order::Step(_) | Order::Path(_)));
    }
}

#[cfg(test)]
mod tests {
    use kinetix_core::Direction;

    use super::*;

    const TURN: Order = Order::Turn(Direction::North);

    #[test]
    fn the_player_comes_before_programs() {
        let mut queue = Queue::default();
        assert!(queue.ask(Asker::Program, Order::Step(Way::West), 0));
        assert!(queue.ask(Asker::Program, TURN, 0));
        assert!(queue.ask(Asker::Player, Order::Leave, 0));
        queue.press(Way::East, 0);
        assert!(!queue.ask(Asker::Program, Order::Step(Way::West), 0));
        let left: Vec<_> = std::iter::from_fn(|| queue.next(0)).collect();
        assert_eq!(left, [Order::Leave, Order::Step(Way::East), TURN]);
        queue.release(Way::East);
        queue.stepped(Some(Way::East), 50, 300);
        assert!(!queue.ask(Asker::Program, Order::Step(Way::West), 900));
        assert!(queue.ask(Asker::Program, Order::Step(Way::West), 1_000));
    }

    #[test]
    fn nothing_passes_the_limits() {
        let mut queue = Queue::default();
        let mut sent = Vec::new();
        for now in 0..5_000 {
            queue.ask(if now % 3 == 0 { Asker::Player } else { Asker::Program }, TURN, now);
            assert!(queue.waiting.len() <= 2 * MOST_WAITING);
            sent.extend(queue.next(now).map(|_| now));
        }
        let most = sent.iter().map(|from| sent.iter().filter(|at| (*from..from + SECOND).contains(at)).count()).max();
        assert_eq!(most, Some(MOST_IN_A_SECOND));

        let mut queue = Queue::default();
        let mut sent = 0;
        for now in 0..SECOND {
            queue.ask(Asker::Program, TURN, now);
            sent += usize::from(queue.next(now).is_some());
        }
        assert_eq!(sent, MOST_BY_PROGRAMS);
        assert!(queue.wake_at(SECOND - 1).is_some_and(|at| at >= SECOND));
        // The player still has room.
        queue.press(Way::East, SECOND - 1);
        assert_eq!(queue.next(SECOND - 1), Some(Order::Step(Way::East)));
    }
}
