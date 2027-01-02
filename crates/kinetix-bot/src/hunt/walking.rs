// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the hunt goes from one point to the next one, and what it does when it does not get there.

use kinetix_core::{Position, Way};

use super::{Act, Done, Ended, FREE, Hunt, Hunter, Land, Next, SKIPS, STILL, TRIES, USE, USES, Walk};
use crate::areas::distance;
use crate::route::Step;

impl Hunter {
    pub(super) fn climb(
        &mut self,
        at: Position,
        way: Way,
        hunt: &Hunt,
        route: &[Step],
        land: &Land<'_>,
        now: u64,
    ) -> Next {
        let stepped = self.done.and_then(|done| Some((done.at?, done.count)));
        // Taken to another place of the same floor.
        if stepped.is_some() && distance(land.own, at) > 2 {
            return Next::Pass;
        }
        if land.own != at {
            let next = self.walk_to(at, false, hunt, route, land, now);
            if matches!(next, Next::Act(Act::Go { .. })) && self.done.is_none() {
                // The tile itself may be the one that takes the character away.
                self.done = Some(Done::default());
            }
            return next;
        }
        match stepped {
            Some((since, _)) if now < since + USE => Next::Wait,
            Some((_, count)) if count >= USES => self.end(Ended::Stuck),
            _ => Next::Act(Act::Step(way)),
        }
    }

    /// Goes there, and finds out when it does not get there.
    pub(super) fn walk_to(
        &mut self,
        to: Position,
        can_skip: bool,
        hunt: &Hunt,
        route: &[Step],
        land: &Land<'_>,
        now: u64,
    ) -> Next {
        let walk = self.walk.get_or_insert_with(|| Walk { from: land.own, ..Walk::default() });
        if let Some(since) = walk.since {
            if walk.from != land.own {
                *walk = Walk { from: land.own, since: Some(now), ..Walk::default() };
                // Only who moves is free.
                self.skips = 0;
                return Next::Wait;
            }
            if now < since + STILL {
                return Next::Wait;
            }
            if !walk.is_counted {
                (walk.tries, walk.is_counted) = (walk.tries + 1, true);
                if walk.tries == TRIES - 1 && land.has_targets && is_blocked(land) {
                    (self.free_until, self.walk) = (now + FREE, None);
                    return Next::Wait;
                }
                if walk.tries >= TRIES {
                    self.skips += 1;
                    let is_last = self.point + 1 >= route.len() && !hunt.repeats;
                    if !can_skip || is_last || self.skips > SKIPS.min(route.len()) {
                        return self.end(Ended::Stuck);
                    }
                    return Next::Pass;
                }
            }
        }
        Next::Act(Act::Go { to, crosses: hunt.crosses && walk.tries >= 2 })
    }
}

/// Someone who can be attacked is beside the character.
pub(super) fn is_blocked(land: &Land<'_>) -> bool {
    land.monsters.iter().any(|monster| distance(monster.at, land.own) <= 1)
}
