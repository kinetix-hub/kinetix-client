// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Walks far: the server only takes some steps at a time, so the way is asked for in parts.

use kinetix_core::Position;
use kinetix_explored::{Route, find};
use kinetix_protocol::Order;

/// More than a part of the way has. Who is farther from its end was taken somewhere else.
const FAR: i32 = 12;

#[derive(Default)]
pub struct Journey {
    goal: Option<Position>,
    /// Where the part that was asked for ends, and where the character was then.
    part: Option<(Position, Position)>,
}

fn apart(one: Position, other: Position) -> i32 {
    let apart = |one: u16, other: u16| (i32::from(one) - i32::from(other)).abs();
    apart(one.x, other.x).max(apart(one.y, other.y))
}

impl Journey {
    pub fn go(&mut self, to: Position) {
        *self = Self { goal: Some(to), part: None };
    }

    pub fn give_up(&mut self) {
        *self = Self::default();
    }

    /// What to ask the server for now, or why there is no way.
    pub fn next(&mut self, own: Position, cost: impl Fn(Position) -> u8) -> (Option<Order>, Option<&'static str>) {
        let Some(goal) = self.goal else { return (None, None) };
        if let Some((end, asked_at)) = self.part {
            // ASSUMED(15.40): a stair or a teleport in the middle ends it.
            if own.z != end.z || apart(own, end) > FAR {
                self.give_up();
                return (None, None);
            }
            // The next part comes before this one ends, so that the character does not stop.
            if apart(own, end) > 1 || own == asked_at {
                return (None, None);
            }
        }
        let refusal = match find(own, goal, cost) {
            Route::Steps { steps, arrives } => {
                let end = steps.iter().try_fold(own, |at, way| {
                    let (x, y) = way.offset();
                    at.moved(x, y, 0)
                });
                self.part = end.map(|end| (end, own));
                if arrives {
                    self.give_up();
                }
                return (Some(Order::Path(steps)), None);
            }
            Route::Here => None,
            Route::Above => Some("First go upstairs."),
            Route::Below => Some("First go downstairs."),
            Route::TooFar => Some("Destination is out of range."),
            Route::Closed => Some("There is no way."),
        };
        self.give_up();
        (None, refusal)
    }
}

#[cfg(test)]
mod tests {
    use kinetix_core::Way;

    use super::*;

    const HOME: Position = Position { x: 1000, y: 1000, z: 7 };

    #[test]
    fn a_long_way_is_asked_for_before_each_part_ends() {
        let mut journey = Journey::default();
        assert_eq!(journey.next(HOME, |_| 100), (None, None));
        let to = Position { x: 1020, ..HOME };
        journey.go(to);
        let (mut own, mut left, mut asked) = (HOME, Vec::new(), 0);
        for _ in 0..40 {
            if let (Some(Order::Path(steps)), None) = journey.next(own, |_| 100) {
                (left, asked) = (steps, asked + 1);
            }
            // The same moment again asks for nothing.
            assert_eq!(journey.next(own, |_| 100), (None, None));
            if !left.is_empty() {
                assert_eq!(left.remove(0), Way::East);
                own.x += 1;
            }
        }
        // Parts of eight steps, each one asked for a step before the other ends.
        assert_eq!((own, asked), (to, 3));
    }

    #[test]
    fn who_is_taken_elsewhere_or_has_no_way_stops() {
        let mut journey = Journey::default();
        let mut try_to = |to: Position, cost: u8| {
            journey.go(to);
            journey.next(HOME, |_| cost)
        };
        assert_eq!(try_to(Position { z: 6, ..HOME }, 1).1, Some("First go upstairs."));
        assert_eq!(try_to(Position { z: 8, ..HOME }, 1).1, Some("First go downstairs."));
        assert_eq!(try_to(Position { x: 1200, ..HOME }, 1).1, Some("Destination is out of range."));
        assert_eq!(try_to(Position { x: 1005, ..HOME }, 255).1, Some("There is no way."));
        assert_eq!(try_to(HOME, 1), (None, None));
        for elsewhere in [Position { x: 1006, z: 8, ..HOME }, Position { x: 1100, ..HOME }] {
            journey.go(Position { x: 1050, ..HOME });
            assert!(journey.next(HOME, |_| 1).0.is_some());
            assert_eq!(journey.next(elsewhere, |_| 1), (None, None));
            assert_eq!(journey.next(Position { x: 1007, ..HOME }, |_| 1), (None, None));
        }
    }
}
