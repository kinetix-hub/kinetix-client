// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Walks a route, stops to fight, goes to what the monsters left and frees itself when something is in the way.
//!
//! One thing walks at a time: the player, then the fight, the loot and the route.

use kinetix_core::{Position, Way};

use crate::areas::distance;
use crate::route::Step;
use crate::supplies::Supplies;
use crate::town::{After, Deed, Errand, Town};
use crate::view::Monster;

/// Who loses no life for this long cannot be reached.
const FIGHT: u64 = 10_000;
/// How long who is in the way is attacked when the others are passed by.
const FREE: u64 = 10_000;
/// How long the server takes to give what is around, to begin to go there, and to arrive.
const TAKE: u64 = 600;
const LEAVE: u64 = 1_500;
const ARRIVE: u64 = 6_000;
/// How long what stayed in a corpse is not looked for again.
const LEFT: u64 = 60_000;
const MOST_LEFT: usize = 64;
/// How long a thing takes to be used, also when the server walks there first, and how many times it is tried.
const USE: u64 = 1_000;
const USE_FAR: u64 = 5_000;
const USES: u32 = 3;
/// How near the server walks to a thing by itself.
const NEAR: i32 = 5;
/// How far from where the step says another locker is as good.
const DEPOT: i32 = 3;
/// Longer than the slowest step.
const STILL: u64 = 1_500;
const TRIES: u32 = 4;
/// Points left behind one after the other, without moving.
const SKIPS: usize = 5;
/// How far the first point can be.
const START: i32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunt {
    pub is_on: bool,
    /// Stops to fight. If not, the monsters are passed by.
    pub fights: bool,
    /// How many monsters make it stop.
    pub monsters: u32,
    pub loots: bool,
    /// Begins again after the end.
    pub repeats: bool,
    /// Goes through fire, poison and energy when there is no other way.
    pub crosses: bool,
    pub supplies: Supplies,
}

/// Something that the character does because of the route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Go {
        to: Position,
        crosses: bool,
    },
    Step(Way),
    Use {
        at: Position,
        item: u16,
    },
    UseWith {
        at: Position,
        item: u16,
    },
    Loot {
        at: Position,
    },
    Halt,
    /// Stops attacking who cannot be reached.
    LetGo {
        creature: u32,
    },
    Town(Deed),
}

/// Whether the thing of a step is there to be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    Yes,
    /// It is as it would be after it, as a door that is open.
    Done,
    Missing,
}

/// What the hunt looks at.
pub struct Land<'a> {
    pub own: Position,
    /// The player walks, or follows someone.
    pub is_by_hand: bool,
    pub is_safe: bool,
    /// The combat chooses who is attacked.
    pub has_targets: bool,
    /// The monster that is attacked, if nothing is between.
    pub target: Option<u32>,
    /// The ones that can be attacked.
    pub monsters: &'a [Monster],
    /// The tiles with something to take, and how many corpses there have it.
    pub corpses: &'a [(Position, usize)],
    pub ready: &'a dyn Fn(&Step) -> Ready,
    pub amount: &'a dyn Fn(u16) -> u32,
    pub town: &'a Town<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Walking,
    Fighting,
    Looting,
    Waiting,
    /// Talks, trades or puts things in the stash.
    Dealing,
    /// The player has the character.
    Paused,
}

/// Why it does not go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Finished,
    Stuck,
    /// No point of the route is on this floor.
    Lost,
    NoLabel,
    /// What a step uses is not carried.
    NoTool,
    /// It has nowhere to go to.
    Empty,
    /// The one that a step talks to is not there, or does not do what is asked.
    NoAnswer,
    /// The depot is not beside where a step says.
    NoStash,
    /// There is too little left and no way to have more.
    Unsupplied,
}

#[derive(Debug, Default)]
struct Walk {
    from: Position,
    since: Option<u64>,
    tries: u32,
    is_counted: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Done {
    /// Nothing while the character is still on its way to the step.
    at: Option<u64>,
    count: u32,
}

#[derive(Debug, Clone, Copy)]
struct Taking {
    at: Position,
    from: Position,
    since: u64,
    near: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct Watched {
    id: u32,
    life: u8,
    since: u64,
}

/// What comes after looking at a step.
enum Next {
    Act(Act),
    Wait,
    Pass,
    Again,
}

/// Where a hunt is.
#[derive(Debug, Default)]
pub struct Hunter {
    point: usize,
    phase: Phase,
    ended: Option<Ended>,
    is_fighting: bool,
    free_until: u64,
    watched: Option<Watched>,
    taking: Option<Taking>,
    /// What stayed in the corpses where it was.
    left: Vec<(Position, usize, u64)>,
    walk: Option<Walk>,
    done: Option<Done>,
    waits_until: Option<u64>,
    skips: usize,
    errand: Option<Errand>,
    /// On the way to the town and back, with the label where the hunt goes on.
    trip: Option<String>,
}

impl Hunter {
    /// Begins at the nearest point of this floor.
    pub fn begin(route: &[Step], own: Position) -> Result<Self, Ended> {
        if route.is_empty() {
            return Err(Ended::Empty);
        }
        let far = |step: &Step| match step {
            Step::Walk(at) | Step::Keep(at) | Step::Talk { at, .. } if at.z == own.z => {
                Some(distance(*at, own)).filter(|far| *far <= START)
            }
            _ => None,
        };
        let near = route.iter().enumerate().filter_map(|(point, step)| Some((far(step)?, point)));
        near.min().map(|(_, point)| Self::begin_at(point)).ok_or(Ended::Lost)
    }

    pub fn begin_at(point: usize) -> Self {
        Self { point, ..Self::default() }
    }

    pub fn point(&self) -> usize {
        self.point
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn ended(&self) -> Option<Ended> {
        self.ended
    }

    /// Someone may be chosen to be attacked.
    pub fn fights(&self) -> bool {
        self.is_fighting
    }

    /// What to do now, or nothing while it waits.
    pub fn decide(&mut self, hunt: &Hunt, route: &[Step], land: &Land<'_>, now: u64) -> Option<Act> {
        if self.ended.is_some() {
            return None;
        }
        if land.is_by_hand {
            (self.phase, self.is_fighting) = (Phase::Paused, false);
            (self.walk, self.taking, self.watched, self.errand) = (None, None, None, None);
            return None;
        }
        let was_fighting = self.is_fighting;
        self.is_fighting = self.wants_fight(hunt, land, now);
        if self.is_fighting {
            self.phase = Phase::Fighting;
            (self.walk, self.taking, self.errand) = (None, None, None);
            return if was_fighting { self.watch(land, now) } else { Some(Act::Halt) };
        }
        self.watched = None;
        if let Some(act) = self.loot(hunt, land, now) {
            (self.phase, self.walk) = (Phase::Looting, None);
            return act;
        }
        let comes_back = || route.iter().any(|step| matches!(step, Step::Check(_) | Step::Talk { .. }));
        if !land.is_safe && hunt.supplies.is_short(land.amount) && !comes_back() {
            self.ended = Some(Ended::Unsupplied);
            return None;
        }
        self.follow(hunt, route, land, now)
    }

    /// It really left. What could not leave is decided again.
    pub fn did(&mut self, act: &Act, own: Position, now: u64) {
        match act {
            Act::Go { .. } => {
                if let Some(walk) = &mut self.walk {
                    (walk.since, walk.is_counted) = (Some(now), false);
                }
            }
            Act::Step(_) | Act::Use { .. } | Act::UseWith { .. } => {
                let count = self.done.map_or(0, |done| done.count);
                self.done = Some(Done { at: Some(now), count: count + 1 });
                self.walk = None;
            }
            Act::Loot { at } => self.taking = Some(Taking { at: *at, from: own, since: now, near: None }),
            Act::LetGo { .. } => self.watched = None,
            Act::Town(deed) => {
                self.walk = None;
                self.errand.get_or_insert_default().did(deed, now);
            }
            Act::Halt => {}
        }
    }

    fn wants_fight(&self, hunt: &Hunt, land: &Land<'_>, now: u64) -> bool {
        if land.is_safe {
            return false;
        }
        // Also who the player chose.
        if land.target.is_some() {
            return true;
        }
        if !land.has_targets {
            return false;
        }
        if now < self.free_until {
            return is_blocked(land);
        }
        let least = if self.is_fighting { 1 } else { hunt.monsters.max(1) };
        hunt.fights && land.monsters.len() >= least as usize
    }

    /// Who loses no life is behind something.
    fn watch(&mut self, land: &Land<'_>, now: u64) -> Option<Act> {
        let target = land.target.and_then(|id| land.monsters.iter().find(|monster| monster.id == id));
        let Some(&Monster { id, life, .. }) = target else {
            self.watched = None;
            return None;
        };
        match self.watched {
            Some(watched) if watched.id == id && life >= watched.life => {
                (now >= watched.since + FIGHT).then_some(Act::LetGo { creature: id })
            }
            _ => {
                self.watched = Some(Watched { id, life, since: now });
                None
            }
        }
    }

    /// The server gives what is on the nine tiles around at once. Nothing when there is nothing to take, and `None`
    /// inside while it waits.
    fn loot(&mut self, hunt: &Hunt, land: &Land<'_>, now: u64) -> Option<Option<Act>> {
        if !hunt.loots {
            self.taking = None;
            return None;
        }
        let there = |at: Position| land.corpses.iter().find(|(other, _)| *other == at).map_or(0, |(_, count)| *count);
        // Fewer than before were taken by someone, so one more is a new one.
        self.left.retain_mut(|(at, count, until)| {
            *count = (*count).min(there(*at));
            *count > 0 && now < *until
        });
        if let Some(mut taking) = self.taking {
            let is_near = taking.at.z == land.own.z && distance(taking.at, land.own) <= 1;
            let near = *taking.near.get_or_insert(now);
            taking.near = is_near.then_some(near);
            self.taking = Some(taking);
            let waits = match taking.near {
                Some(near) => now < near + TAKE,
                None => now < taking.since + if taking.from == land.own { LEAVE } else { ARRIVE },
            };
            if waits && there(taking.at) > 0 {
                return Some(None);
            }
            let is_done = |at: Position| at == taking.at || (is_near && distance(at, land.own) <= 1);
            for (at, count) in land.corpses.iter().filter(|(at, _)| is_done(*at)) {
                self.left.retain(|(other, ..)| other != at);
                if self.left.len() < MOST_LEFT {
                    self.left.push((*at, *count, now + LEFT));
                }
            }
            self.taking = None;
        }
        let is_new = |at: Position, count: usize| {
            at.z == land.own.z && self.left.iter().all(|(other, left, _)| *other != at || count > *left)
        };
        let new = land.corpses.iter().filter(|(at, count)| is_new(*at, *count));
        new.min_by_key(|(at, _)| (distance(*at, land.own), *at)).map(|(at, _)| Some(Act::Loot { at: *at }))
    }

    fn advance(&mut self, point: usize) {
        (self.point, self.walk, self.done, self.waits_until, self.errand) = (point, None, None, None, None);
    }

    fn end(&mut self, why: Ended) -> Next {
        self.ended = Some(why);
        Next::Wait
    }

    fn follow(&mut self, hunt: &Hunt, route: &[Step], land: &Land<'_>, now: u64) -> Option<Act> {
        self.phase = Phase::Walking;
        let mut has_places = false;
        // Labels and jumps take no time, so a route made only of them would never end.
        for _ in 0..=route.len() {
            if self.point >= route.len() {
                if !hunt.repeats || route.is_empty() {
                    self.end(Ended::Finished);
                    return None;
                }
                self.advance(0);
            }
            let is_elsewhere = |step: &&Step| step.place().is_some_and(|at| at.z != land.own.z);
            let mut step = route.get(self.point);
            if self.errand.as_ref().is_some_and(|errand| errand.has_travelled(land.own)) {
                step = None;
            }
            if step.is_some_and(|step| is_elsewhere(&step)) {
                if self.done.is_some() {
                    // It worked, and what comes after it may also be a label.
                    step = None;
                } else if let Some(point) = next_on_floor(route, self.point, land.own.z, hunt.repeats) {
                    self.advance(point);
                    step = route.get(point);
                } else {
                    self.end(Ended::Lost);
                    return None;
                }
            }
            has_places |= step.is_none_or(|step| step.place().is_some());
            match step.map_or(Next::Pass, |step| self.act(step, hunt, route, land, now)) {
                Next::Act(act) => return Some(act),
                Next::Wait => return None,
                Next::Pass => self.advance(self.point + 1),
                Next::Again => {}
            }
        }
        // On a route of one tile it stays there and fights what comes.
        if !has_places {
            self.end(Ended::Empty);
        }
        None
    }

    fn act(&mut self, step: &Step, hunt: &Hunt, route: &[Step], land: &Land<'_>, now: u64) -> Next {
        match step {
            Step::Walk(at) => {
                let far = distance(land.own, *at);
                let after = route.get(self.point + 1).or_else(|| route.first().filter(|_| hunt.repeats));
                // The next one can also be reached from beside it.
                let is_loose = matches!(after, Some(Step::Walk(after)) if after.z == at.z && after != at);
                if far == 0 || (far == 1 && is_loose) {
                    Next::Pass
                } else {
                    self.walk_to(*at, true, hunt, route, land, now)
                }
            }
            Step::Stairs(at, way) => self.climb(*at, *way, hunt, route, land, now),
            Step::Use { at, item } | Step::UseWith { at, item } => {
                let (at, item) = (*at, *item);
                if let Some(Done { at: Some(since), count }) = self.done {
                    if now < since + USE || (now < since + USE_FAR && distance(land.own, at) > 1) {
                        return Next::Wait;
                    }
                    let after = route.get(self.point + 1).and_then(Step::place);
                    if after.is_none_or(|after| after.z == at.z) {
                        return Next::Pass;
                    }
                    if count >= USES {
                        return self.end(Ended::Stuck);
                    }
                }
                if distance(land.own, at) > NEAR {
                    return self.walk_to(at, false, hunt, route, land, now);
                }
                let has_tool = matches!(step, Step::UseWith { .. });
                if has_tool && (land.amount)(item) == 0 {
                    return self.end(Ended::NoTool);
                }
                match (land.ready)(step) {
                    Ready::Yes if has_tool => Next::Act(Act::UseWith { at, item }),
                    Ready::Yes => Next::Act(Act::Use { at, item }),
                    Ready::Done => Next::Pass,
                    Ready::Missing => self.end(Ended::Stuck),
                }
            }
            Step::Label(name) => {
                // It went to the town for nothing, and would go again and again.
                let is_back = self.trip.take_if(|trip| trip == name).is_some();
                if is_back && hunt.supplies.sends_away(land.amount, land.town.capacity) {
                    return self.end(Ended::Unsupplied);
                }
                Next::Pass
            }
            Step::Check(name) if hunt.supplies.sends_away(land.amount, land.town.capacity) => {
                self.trip = Some(name.clone());
                Next::Pass
            }
            Step::Talk { at, npc, deal } => {
                let is_there = distance(land.own, *at) <= 1 && Errand::is_near(npc, land);
                if self.errand.is_none() && !is_there && land.own != *at {
                    return self.walk_to(*at, false, hunt, route, land, now);
                }
                let after = self.errand.get_or_insert_default().talk(npc, deal, &hunt.supplies, land, now);
                self.deal(after)
            }
            Step::Keep(at) => {
                let is_there = land.town.has_stash && distance(land.own, *at) <= DEPOT;
                if self.errand.is_none() && !is_there && land.own != *at {
                    return self.walk_to(*at, false, hunt, route, land, now);
                }
                let after = self.errand.get_or_insert_default().stow(&hunt.supplies, land, now);
                self.deal(after)
            }
            Step::Jump(name) | Step::Check(name) => {
                let label = route.iter().position(|step| matches!(step, Step::Label(other) if other == name));
                let Some(point) = label else { return self.end(Ended::NoLabel) };
                self.advance(point);
                Next::Again
            }
            Step::Wait(seconds) => {
                let until = *self.waits_until.get_or_insert(now + u64::from(*seconds) * 1_000);
                if now >= until {
                    return Next::Pass;
                }
                self.phase = Phase::Waiting;
                Next::Wait
            }
        }
    }

    fn deal(&mut self, after: After) -> Next {
        self.phase = Phase::Dealing;
        match after {
            After::Do(deed) => Next::Act(Act::Town(deed)),
            After::Wait => Next::Wait,
            After::Done => Next::Pass,
            After::Fail(why) => self.end(why),
        }
    }

    fn climb(&mut self, at: Position, way: Way, hunt: &Hunt, route: &[Step], land: &Land<'_>, now: u64) -> Next {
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
    fn walk_to(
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
fn is_blocked(land: &Land<'_>) -> bool {
    land.monsters.iter().any(|monster| distance(monster.at, land.own) <= 1)
}

/// The first step after this one that is of this floor.
fn next_on_floor(route: &[Step], point: usize, floor: u8, repeats: bool) -> Option<usize> {
    let is_here = |step: &Step| step.place().is_some_and(|at| at.z == floor);
    let all = route.iter().enumerate();
    let after = all.clone().skip(point + 1).find(|(_, step)| is_here(step));
    after.or_else(|| all.take(point).find(|(_, step)| repeats && is_here(step))).map(|(point, _)| point)
}
